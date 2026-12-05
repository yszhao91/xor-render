#[cfg(feature = "hot-reload")]
use crate::events::ResourceEvent;
#[cfg(feature = "hot-reload")]
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
#[cfg(feature = "hot-reload")]
use parking_lot::Mutex;
#[cfg(feature = "hot-reload")]
use std::path::Path;
#[cfg(feature = "hot-reload")]
use std::sync::mpsc::{channel, Receiver};
#[cfg(feature = "hot-reload")]
use std::sync::Arc;
#[cfg(feature = "hot-reload")]
use xor_base::XorResult;

#[cfg(feature = "hot-reload")]
/// 中文说明：FileWatcher 监控文件系统变化。
pub struct FileWatcher {
    _watcher: RecommendedWatcher,
    receiver: Arc<Mutex<Receiver<ResourceEvent>>>,
}

#[cfg(feature = "hot-reload")]
impl FileWatcher {
    /// 中文说明：创建新的文件监控器。
    pub fn new<P: AsRef<Path>>(path: P) -> XorResult<Self> {
        let (tx, rx) = channel();
        let sender = Arc::new(tx);

        let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                for resource_event in Self::convert_event(event) {
                    let _ = sender.send(resource_event);
                }
            }
        })
        .map_err(|e| xor_base::XorError::message(e.to_string()))?;

        watcher
            .watch(path.as_ref(), RecursiveMode::Recursive)
            .map_err(|e| xor_base::XorError::message(e.to_string()))?;

        Ok(Self {
            _watcher: watcher,
            receiver: Arc::new(Mutex::new(rx)),
        })
    }

    /// 中文说明：轮询文件变更事件。
    pub fn poll_events(&self) -> Vec<ResourceEvent> {
        let mut events = Vec::new();
        let receiver = self.receiver.lock();

        while let Ok(event) = receiver.try_recv() {
            events.push(event);
        }

        events
    }

    /// 中文说明：转换 notify 事件为资源事件。
    fn convert_event(event: Event) -> Vec<ResourceEvent> {
        event
            .paths
            .into_iter()
            .filter_map(|path| match event.kind {
                EventKind::Create(_) => Some(ResourceEvent::Created(path)),
                EventKind::Modify(_) => Some(ResourceEvent::Modified(path)),
                EventKind::Remove(_) => Some(ResourceEvent::Deleted(path)),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
#[cfg(feature = "hot-reload")]
mod tests {
    use super::*;
    use std::fs;
    use std::thread;
    use std::time::Duration;
    use tempfile::TempDir;

    #[test]
    fn file_watcher_detects_changes() {
        let temp_dir = TempDir::new().unwrap();
        let watcher = FileWatcher::new(temp_dir.path()).unwrap();

        // 创建文件
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "initial content").unwrap();

        // 等待文件系统事件
        thread::sleep(Duration::from_millis(100));

        let events = watcher.poll_events();
        assert!(!events.is_empty());
        assert!(events.iter().any(|e| e.is_created()));
    }

    #[test]
    fn file_watcher_detects_modifications() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "initial").unwrap();

        let watcher = FileWatcher::new(temp_dir.path()).unwrap();

        // 清空初始事件
        thread::sleep(Duration::from_millis(100));
        watcher.poll_events();

        // 修改文件
        fs::write(&test_file, "modified").unwrap();
        thread::sleep(Duration::from_millis(100));

        let events = watcher.poll_events();
        assert!(events.iter().any(|e| e.is_modified()));
    }
}
