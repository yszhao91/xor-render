//! 冷index有界载入；磁盘记录/blob去重计费，不扫描源或修改作者票据。
use super::*;
impl CookArtifactCache {
    pub(in crate::import_pipeline) fn open(project: &Path) -> Self {
        let mut cache = Self {
            root: project
                .canonicalize()
                .unwrap_or_else(|_| project.to_path_buf())
                .join(".xor/cook-artifacts/v1"),
            lock: None,
            limits: Default::default(),
            entries: BTreeMap::new(),
            clock: 0,
            stats: Default::default(),
        };
        match filesystem::WriterLock::acquire(&cache.root) {
            Ok(lock) => {
                cache.lock = Some(lock);
                cache.stats.enabled = true;
            }
            Err(e) => {
                cache.stats.last_error = Some(e.to_string());
                return cache;
            }
        }
        if let Err(e) = cache.load() {
            // 不删除不可验证旧目录，也不让cache损坏阻止实际Cook。
            cache.entries.clear();
            cache.stats.index_resident_bytes = 0;
            cache.lock = None;
            cache.stats.enabled = false;
            cache.stats.last_error = Some(e.to_string());
        }
        cache
    }
    fn load(&mut self) -> XorResult<()> {
        let path = self.root.join("index.json");
        if path.exists() {
            let bytes = filesystem::read(&path, self.limits.max_index_bytes)?;
            // 直接受限目录visitor；不先创建可被短JSON数组放大的无界Value。
            let index: Index = serde_json::from_slice(&bytes).map_err(fail)?;
            if index.entries.len() > self.limits.max_records as usize {
                return Err(fail("index目录超额"));
            }
            if index.version != 1 {
                return Err(fail("未知index版本"));
            }
            for row in index.entries {
                if !hash_name(&row.key)
                    || !hash_name(&row.manifest.digest)
                    || row.blobs.len() > super::super::MAX_TEXTURE_ROLES_PER_SOURCE + 1
                    || row.manifest.bytes > 16 << 20
                    || row
                        .blobs
                        .iter()
                        .any(|b| !hash_name(&b.digest) || b.bytes > 1 << 30)
                    || self.entries.contains_key(&row.key)
                {
                    return Err(fail("index条目非法"));
                }
                self.clock = self.clock.max(row.touched);
                self.entries.insert(row.key.clone(), row);
            }
        }
        self.prune()?;
        // 只有持有项目写锁才冷清理已验证目录的孤立产物，失败保留诊断。
        self.sweep()?;
        Ok(())
    }
    pub(super) fn physical_bytes(&self) -> XorResult<u64> {
        let mut unique = BTreeMap::new();
        let mut total = 0u64;
        for row in self.entries.values() {
            total = total
                .checked_add(row.manifest.bytes)
                .ok_or_else(|| fail("磁盘费用溢出"))?;
            for b in &row.blobs {
                if unique.insert(&b.digest, b.bytes).is_none() {
                    total = total
                        .checked_add(b.bytes)
                        .ok_or_else(|| fail("磁盘费用溢出"))?;
                }
            }
        }
        let index = self.index_bytes()?;
        total
            .checked_add(index.len() as u64)
            .ok_or_else(|| fail("index费用溢出"))
    }
    fn index_bytes(&self) -> XorResult<Vec<u8>> {
        let bytes = serde_json::to_vec(&Index {
            version: 1,
            entries: self.entries.values().cloned().collect(),
        })
        .map_err(fail)?;
        if bytes.len() as u64 > self.limits.max_index_bytes.clamp(32, 64 << 20) {
            return Err(fail("index超过额度"));
        }
        Ok(bytes)
    }
    pub(super) fn persist(&mut self) -> XorResult<()> {
        // 所有冷index发布统一先计旧实际文件与完整temp，公开缩限不能提前退款。
        self.admit_index_replacement()?;
        filesystem::replace(&self.root.join("index.json"), &self.index_bytes()?)?;
        // 费用只在冷commit/GC后更新。外部篡改在下次冷打开/命中校验发现，热getter不扫盘。
        self.stats.records = self.entries.len() as u64;
        self.stats.disk_bytes = self.physical_bytes()?;
        self.stats.index_resident_bytes = self.directory_bytes()?;
        Ok(())
    }
    pub(super) fn prune(&mut self) -> XorResult<()> {
        loop {
            if self.entries.len() <= self.limits.max_records.min(100_000) as usize
                && self.index_bytes().is_ok()
                && self.physical_bytes()? <= self.limits.max_disk_bytes
            {
                break;
            }
            let Some(key) = self
                .entries
                .values()
                .min_by_key(|e| e.touched)
                .map(|e| e.key.clone())
            else {
                break;
            };
            self.entries.remove(&key);
            self.stats.evictions += 1;
        }
        self.persist()
    }
    pub(super) fn sweep(&mut self) -> XorResult<()> {
        let records = self
            .entries
            .values()
            .map(|e| format!("{}-{}.json", e.key, e.manifest.digest))
            .collect::<std::collections::BTreeSet<_>>();
        let blobs = self
            .entries
            .values()
            .flat_map(|e| e.blobs.iter().map(|b| format!("{}.bin", b.digest)))
            .collect::<std::collections::BTreeSet<_>>();
        for (dir, keep) in [("records", records), ("blobs", blobs)] {
            for item in std::fs::read_dir(self.root.join(dir)).map_err(fail)? {
                let item = item.map_err(fail)?;
                filesystem::check_path(&item.path())?;
                let name = item
                    .file_name()
                    .into_string()
                    .map_err(|_| fail("缓存文件名非UTF8"))?;
                if !keep.contains(&name) && item.file_type().map_err(fail)?.is_file() {
                    std::fs::remove_file(item.path()).map_err(fail)?;
                }
            }
        }
        self.observe_disk()
    }
}
