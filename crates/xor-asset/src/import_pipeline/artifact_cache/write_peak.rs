//! 首次文件替换前计算完整顺序峰值；不把同SHA坏旧文件与新temp去重。
use super::*;

impl CookArtifactCache {
    pub(super) fn actual_write_peak(&self, new: &Entry, index_bytes: u64) -> XorResult<u64> {
        let mut current = self.actual_disk_bytes()?;
        let mut peak = current;
        let mut blobs = BTreeMap::new();
        for blob in &new.blobs {
            if blobs
                .insert(&blob.digest, blob.bytes)
                .is_some_and(|previous| previous != blob.bytes)
            {
                return Err(fail("同SHA长度冲突"));
            }
        }
        let mut visited = std::collections::BTreeSet::new();
        // 必须沿write.rs的primary→roles顺序，外部增大的旧文件何时退款会改变峰值。
        for blob in &new.blobs {
            if !visited.insert(&blob.digest) {
                continue;
            }
            let name = &blob.digest;
            let bytes = blob.bytes;
            let path = self.root.join("blobs").join(format!("{name}.bin"));
            let old = existing_bytes(&path)?;
            // 与真实write_blob一致：有效SHA无需temp；损坏/增大文件仍完整保留至rename。
            let valid = super::super::fingerprint::source_info(&path, bytes)
                .is_ok_and(|(length, sha)| length == bytes && matches_sha(sha, name));
            if !valid {
                replacement(&mut current, &mut peak, old, bytes)?;
            }
        }
        // record原入口总是原子替换；同路径旧文件实际长度不能用manifest声明替代。
        let record = self
            .root
            .join("records")
            .join(format!("{}-{}.json", new.key, new.manifest.digest));
        replacement(
            &mut current,
            &mut peak,
            existing_bytes(&record)?,
            new.manifest.bytes,
        )?;
        replacement(
            &mut current,
            &mut peak,
            existing_bytes(&self.root.join("index.json"))?,
            index_bytes,
        )?;
        Ok(peak)
    }

    pub(super) fn admit_index_replacement(&self) -> XorResult<()> {
        let bytes = manifest::encoded_len(
            &Index {
                version: 1,
                entries: self.entries.values().cloned().collect(),
            },
            self.limits.max_index_bytes.min(64 << 20),
        )?;
        if self
            .actual_disk_bytes()?
            .checked_add(bytes)
            .is_none_or(|peak| peak > self.limits.max_disk_bytes)
        {
            return Err(fail("LRU index真实旧文件与新temp联合超额"));
        }
        Ok(())
    }
}

fn matches_sha(sha: [u8; 32], name: &str) -> bool {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = name.as_bytes();
    bytes.len() == 64
        && sha
            .iter()
            .zip(bytes.as_chunks::<2>().0)
            .all(|(byte, pair)| {
                pair[0] == HEX[usize::from(byte >> 4)] && pair[1] == HEX[usize::from(byte & 15)]
            })
}

fn existing_bytes(path: &Path) -> XorResult<u64> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            filesystem::check_path(path)?;
            if !metadata.is_file() {
                return Err(fail("缓存替换目的不是普通文件"));
            }
            Ok(metadata.len())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            filesystem::check_path(path.parent().ok_or_else(|| fail("无缓存父目录"))?)?;
            Ok(0)
        }
        Err(error) => Err(fail(error)),
    }
}

fn replacement(current: &mut u64, peak: &mut u64, old: u64, new: u64) -> XorResult<()> {
    *peak = (*peak).max(
        current
            .checked_add(new)
            .ok_or_else(|| fail("实际文件与完整temp峰值溢出"))?,
    );
    *current = current
        .checked_sub(old)
        .and_then(|bytes| bytes.checked_add(new))
        .ok_or_else(|| fail("替换后磁盘费用溢出/实际文件目录变化"))?;
    Ok(())
}
