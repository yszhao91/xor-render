//! 冷写前LRU去重计量；活动read由执行Mutex pin，同key旧成功保留到manifest-last。
use super::*;
impl CookArtifactCache {
    pub(super) fn make_room(&mut self, new: &Entry) -> XorResult<()> {
        loop {
            let mut blobs = BTreeMap::new();
            let mut manifests = BTreeMap::new();
            for row in self.entries.values().chain(std::iter::once(new)) {
                manifests.insert(
                    format!("{}-{}", row.key, row.manifest.digest),
                    row.manifest.bytes,
                );
                for b in &row.blobs {
                    if blobs
                        .insert(&b.digest, b.bytes)
                        .is_some_and(|n| n != b.bytes)
                    {
                        return Err(fail("同SHA长度冲突"));
                    }
                }
            }
            let bytes = manifests
                .values()
                .chain(blobs.values())
                .try_fold(0u64, |n, b| {
                    n.checked_add(*b).ok_or_else(|| fail("磁盘峰值溢出"))
                })?;
            let mut future = self
                .entries
                .values()
                .filter(|e| e.key != new.key)
                .cloned()
                .collect::<Vec<_>>();
            future.push(new.clone());
            let index_allowance = manifest::encoded_len(
                &Index {
                    version: 1,
                    entries: future,
                },
                64 << 20,
            )?;
            let old_index = manifest::encoded_len(
                &Index {
                    version: 1,
                    entries: self.entries.values().cloned().collect(),
                },
                64 << 20,
            )?;
            let index_peak = index_allowance
                .checked_add(old_index)
                .ok_or_else(|| fail("index峰值溢出"))?;
            let fit = bytes
                .checked_add(index_peak)
                .is_some_and(|n| n <= self.limits.max_disk_bytes)
                && self.actual_write_peak(new, index_allowance)? <= self.limits.max_disk_bytes
                && (self.entries.len() + usize::from(!self.entries.contains_key(&new.key)))
                    <= self.limits.max_records as usize
                && index_allowance <= self.limits.max_index_bytes;
            if fit {
                return Ok(());
            }
            let key = self
                .entries
                .values()
                .filter(|e| e.key != new.key)
                .min_by_key(|e| e.touched)
                .map(|e| e.key.clone());
            let Some(key) = key else {
                return Err(fail("新产物与同key旧成功同时存活超额"));
            };
            let removed = self.entries.remove(&key).expect("来自当前目录");
            // LRU的小index也是先写完整temp，不能在数据修复前先越过磁盘上限。
            let result = self.persist();
            if let Err(e) = result {
                self.entries.insert(key, removed);
                return Err(e);
            }
            self.stats.evictions += 1;
            self.sweep()?;
        }
    }
}
