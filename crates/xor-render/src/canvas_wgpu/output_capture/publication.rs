//! 新目录整体发布；写/同步失败只删除本次私有目录，绝不覆盖原输出。
use super::{codecs, CanvasCaptureError as Error, CanvasCapturedFrame};
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(1);
struct Directory {
    path: PathBuf,
    committed: bool,
}
impl Drop for Directory {
    fn drop(&mut self) {
        if !self.committed {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
impl CanvasCapturedFrame {
    /// 必须在冷任务/CLI worker中调用；无窗口event-loop等待或文件写入。
    /// 所选图像先在私有目录sync；独占创建新目录，以frame.json最后链接作为完成标记。
    /// hard_link在同文件系统上不覆盖目标；不支持硬链接时明确失败，不冒险覆盖。
    pub fn write_to_new_directory(mut self, path: &Path) -> Result<(), Error> {
        if path.exists() {
            return Err(Error::Invalid("输出目录已存在，不覆盖原结果"));
        }
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let parent = std::fs::canonicalize(parent)?;
        let name = path
            .file_name()
            .ok_or(Error::Invalid("输出必须是新目录名称"))?;
        let final_path = parent.join(name);
        let mut temp = None;
        for _ in 0..16 {
            let candidate = parent.join(format!(
                ".xor-capture-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match std::fs::create_dir(&candidate) {
                Ok(()) => {
                    temp = Some(Directory {
                        path: candidate,
                        committed: false,
                    });
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        let temp = temp.ok_or(Error::Invalid("无法创建唯一输出工作目录"))?;
        if self.request.channels.sdr {
            let p = self.layout.planes[0].expect("所选SDR");
            let size = self.request.rect.width as usize * self.request.rect.height as usize * 4;
            let mut file = new_file(&temp.path.join("image.png"))?;
            codecs::write_png(
                &mut file,
                self.request.rect.width,
                self.request.rect.height,
                &self.pixels[p.cpu_offset..p.cpu_offset + size],
            )?;
            file.sync_all()?;
        }
        if self.request.channels.has_exr() {
            let mut file = new_file(&temp.path.join("image.exr"))?;
            codecs::write_exr(
                &mut file,
                &self.request,
                &self.layout,
                &self.pixels,
                &mut self.work,
            )?;
            file.sync_all()?;
        }
        let mut metadata = new_file(&temp.path.join("frame.json"))?;
        self.write_metadata(&mut metadata)?;
        metadata.sync_all()?;
        #[cfg(not(target_arch = "wasm32"))]
        drop(metadata);
        // create_dir是跨平台的独占声明；存在的目录（包括竞争创建）绝不替换。
        std::fs::create_dir(&final_path)?;
        let mut published = Directory {
            path: final_path.clone(),
            committed: false,
        };
        for name in ["image.png", "image.exr", "frame.json"] {
            let source = temp.path.join(name);
            if source.exists() {
                std::fs::hard_link(source, final_path.join(name))?;
            }
        }
        published.committed = true;
        // 私有目录在Drop时删除自身链接；完成目录中仍保留已sync的原文件。
        Ok(())
    }
}
fn new_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().create_new(true).write(true).open(path)
}
