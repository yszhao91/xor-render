//! 目录logical owner与磁盘真实大小只在冷commit/GC检查；不是allocator/RSS。
use super::*;
impl CookArtifactCache {
    pub(super) fn directory_bytes(&self) -> XorResult<u64> {
        self.entries.iter().try_fold(0u64, |total, (key, row)| {
            let mut n = std::mem::size_of::<Entry>() as u64
                + key.capacity() as u64
                + row.key.capacity() as u64;
            n = n
                .checked_add(row.manifest.digest.capacity() as u64)
                .and_then(|n| {
                    n.checked_add(row.blobs.capacity() as u64 * std::mem::size_of::<Blob>() as u64)
                })
                .ok_or_else(|| fail("目录owner费用溢出"))?;
            for b in &row.blobs {
                n = n
                    .checked_add(b.digest.capacity() as u64)
                    .ok_or_else(|| fail("目录owner费用溢出"))?;
            }
            total
                .checked_add(n)
                .ok_or_else(|| fail("目录owner费用溢出"))
        })
    }
    /// 冷写/回收使用真实文件长度，外部增大与孤立文件也参加临时峰值。
    pub(super) fn actual_disk_bytes(&self) -> XorResult<u64> {
        let mut actual = 0u64;
        for name in ["records", "blobs"] {
            for item in std::fs::read_dir(self.root.join(name)).map_err(fail)? {
                let item = item.map_err(fail)?;
                filesystem::check_path(&item.path())?;
                if item.file_type().map_err(fail)?.is_file() {
                    actual = actual
                        .checked_add(item.metadata().map_err(fail)?.len())
                        .ok_or_else(|| fail("磁盘费用溢出"))?;
                }
            }
        }
        if self.root.join("index.json").exists() {
            filesystem::check_path(&self.root.join("index.json"))?;
            actual = actual
                .checked_add(
                    std::fs::metadata(self.root.join("index.json"))
                        .map_err(fail)?
                        .len(),
                )
                .ok_or_else(|| fail("index费用溢出"))?;
        }
        Ok(actual)
    }
    pub(super) fn observe_disk(&mut self) -> XorResult<()> {
        let actual = self.actual_disk_bytes()?;
        self.stats.disk_observed_bytes = actual;
        if actual != self.stats.disk_bytes {
            self.stats.last_error =
                Some("实际派生产物大小与最后已发布目录不同；下次读取必须验证".into());
        }
        Ok(())
    }
}
