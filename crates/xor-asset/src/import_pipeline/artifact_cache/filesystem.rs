//! 只读/写内容寻址文件；拒绝链接，临时文件sync后原子替换小index。
use super::*;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT: AtomicU64 = AtomicU64::new(0);
pub(super) struct WriterLock {
    // 真实文件句柄是唯一锁所有者；Drop/进程退出由OS释放，不能删除路径拆出第二锁域。
    _file: std::fs::File,
}
const WRITER_LOCK_MARKER: &[u8] = b"xor-cook-cache-os-lock/1\n";
impl WriterLock {
    pub(super) fn acquire(root: &Path) -> XorResult<Self> {
        for name in ["", "blobs", "records"] {
            let path = root.join(name);
            // 在create_dir_all之前先核已有祖先，避免链接目录使创建逃逸项目缓存域。
            let existing = path
                .ancestors()
                .find(|p| p.exists())
                .ok_or_else(|| fail("无缓存父目录"))?;
            check_path(existing)?;
            std::fs::create_dir_all(&path).map_err(fail)?;
            check_path(&path)?;
        }
        let path = root.join("writer.lock");
        if path.exists() {
            check_path(&path)?;
            if !std::fs::symlink_metadata(&path).map_err(fail)?.is_file() {
                return Err(fail("写锁必须是普通文件"));
            }
        }
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path);
        let mut file = match opened {
            Ok(file) => {
                file.try_lock().map_err(fail)?;
                file
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::install(&path)?,
            Err(error) => return Err(fail(error)),
        };
        // std文件锁自Rust1.89稳定；先持独占锁，才允许读取/初始化marker，不重试抢锁。
        check_path(&path)?;
        let metadata = file.metadata().map_err(fail)?;
        if !metadata.is_file() {
            return Err(fail("写锁必须是普通文件"));
        }
        // 旧PID客户端没有OS锁，不能仅凭try_lock成功接管它，包括尚未写PID的空文件。
        let mut marker = [0u8; WRITER_LOCK_MARKER.len()];
        if metadata.len() != marker.len() as u64 {
            return Err(fail("旧版或未知写锁需确认所有旧客户端退出后人工移走"));
        }
        file.read_exact(&mut marker).map_err(fail)?;
        if marker.as_slice() != WRITER_LOCK_MARKER {
            return Err(fail("旧版或未知写锁需确认所有旧客户端退出后人工移走"));
        }
        // 固定marker不含PID且不重写；持锁后的崩溃不会留下截断记录阻止下一客户端。
        Ok(Self { _file: file })
    }

    fn install(path: &Path) -> XorResult<std::fs::File> {
        let parent = path.parent().ok_or_else(|| fail("写锁无父目录"))?;
        let stamp = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_err(fail)?
            .as_nanos();
        let temporary = parent.join(format!(
            ".writer-lock-{}-{stamp}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(fail)?;
        let installed: XorResult<std::io::Result<()>> = (|| {
            file.try_lock().map_err(fail)?;
            file.write_all(WRITER_LOCK_MARKER).map_err(fail)?;
            file.sync_all().map_err(fail)?;
            // 原子不覆盖发布已完整写入且持锁的同一文件；崩溃不暴露空marker。
            Ok(std::fs::hard_link(&temporary, path))
        })();
        let cleanup = std::fs::remove_file(&temporary);
        let published: std::io::Result<()> = installed?;
        cleanup.map_err(fail)?;
        match published {
            Ok(()) => {
                use std::io::{Seek, SeekFrom};
                file.seek(SeekFrom::Start(0)).map_err(fail)?;
                Ok(file)
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                // 只处理一次发布竞争，不抢旧锁、不循环；新/旧客户端均经原marker准入。
                #[cfg(not(target_arch = "wasm32"))]
                drop(file);
                check_path(path)?;
                if !std::fs::symlink_metadata(path).map_err(fail)?.is_file() {
                    return Err(fail("写锁必须是普通文件"));
                }
                let file = std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(path)
                    .map_err(fail)?;
                file.try_lock().map_err(fail)?;
                Ok(file)
            }
            Err(error) => Err(fail(error)),
        }
    }
}

#[cfg(test)]
#[path = "filesystem/writer_lock_tests.rs"]
mod writer_lock_tests;
pub(super) fn check_path(path: &Path) -> XorResult<()> {
    for part in path.ancestors() {
        let m = std::fs::symlink_metadata(part).map_err(fail)?;
        #[cfg(windows)]
        let link = {
            use std::os::windows::fs::MetadataExt;
            m.file_type().is_symlink() || m.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let link = m.file_type().is_symlink();
        if link {
            return Err(fail("产物路径不允许链接"));
        }
    }
    Ok(())
}
pub(super) fn read(path: &Path, max: u64) -> XorResult<Vec<u8>> {
    check_path(path)?;
    let mut file = std::fs::File::open(path).map_err(fail)?;
    let size = file.metadata().map_err(fail)?.len();
    if size > max || !file.metadata().map_err(fail)?.is_file() {
        return Err(fail("文件长度/类型无效"));
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(usize::try_from(size).map_err(fail)?)
        .map_err(fail)?;
    Read::by_ref(&mut file)
        .take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(fail)?;
    if bytes.len() as u64 != size {
        return Err(fail("读取期间长度变化"));
    }
    Ok(bytes)
}
pub(super) fn replace(path: &Path, bytes: &[u8]) -> XorResult<()> {
    let parent = path.parent().ok_or_else(|| fail("无父目录"))?;
    check_path(parent)?;
    if path.exists() {
        check_path(path)?;
    }
    let temp = parent.join(format!(
        ".{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(fail)?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    #[cfg(not(target_arch = "wasm32"))]
    drop(file);
    let result = result.and_then(|_| std::fs::rename(&temp, path));
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(fail(e));
    }
    Ok(())
}
