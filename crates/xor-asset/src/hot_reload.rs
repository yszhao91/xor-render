#[cfg(feature = "hot-reload")]
use crate::asset_id::AssetId;
#[cfg(feature = "hot-reload")]
use crate::dependency_graph::DependencyGraph;
#[cfg(feature = "hot-reload")]
use crate::version_manager::{AssetVersion, AssetVersionManager};
#[cfg(feature = "hot-reload")]
use crate::watcher::FileWatcher;
#[cfg(feature = "hot-reload")]
use parking_lot::Mutex;
#[cfg(feature = "hot-reload")]
use std::collections::HashMap;
#[cfg(feature = "hot-reload")]
use std::path::{Path, PathBuf};
#[cfg(feature = "hot-reload")]
use std::sync::Arc;
#[cfg(feature = "hot-reload")]
use xor_base::XorResult;

#[cfg(feature = "hot-reload")]
/// 资源重载回调函数类型
///
/// 参数：
/// - asset_id: 资源ID
/// - path: 资源文件路径
/// - version: 新版本号
pub type ReloadCallback = Arc<dyn Fn(&AssetId, &PathBuf, AssetVersion) + Send + Sync>;

#[cfg(feature = "hot-reload")]
/// 热重载管理器
///
/// 管理资源的热重载，支持：
/// - 文件监控和变更检测
/// - 版本管理和变更追踪
/// - 依赖关系处理（级联重载）
/// - 重载回调注册和触发
pub struct HotReloadManager {
    /// 文件监控器
    watcher: FileWatcher,
    /// 版本管理器
    version_manager: Arc<Mutex<AssetVersionManager>>,
    /// 依赖图
    dependency_graph: Arc<Mutex<DependencyGraph>>,
    /// 路径到资源ID的映射
    path_to_asset: Arc<Mutex<HashMap<PathBuf, AssetId>>>,
    /// 资源重载回调
    callbacks: Arc<Mutex<HashMap<AssetId, Vec<ReloadCallback>>>>,
}

#[cfg(feature = "hot-reload")]
impl HotReloadManager {
    /// 创建新的热重载管理器
    pub fn new<P: AsRef<Path>>(watch_path: P) -> XorResult<Self> {
        let watcher = FileWatcher::new(watch_path)?;
        Ok(Self {
            watcher,
            version_manager: Arc::new(Mutex::new(AssetVersionManager::new())),
            dependency_graph: Arc::new(Mutex::new(DependencyGraph::new())),
            path_to_asset: Arc::new(Mutex::new(HashMap::new())),
            callbacks: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    /// 注册资源
    ///
    /// 将资源路径与资源ID关联，并初始化版本信息
    pub fn register_asset(&self, asset_id: AssetId, path: PathBuf) {
        let mut path_to_asset = self.path_to_asset.lock();
        path_to_asset.insert(path, asset_id);

        let mut version_manager = self.version_manager.lock();
        version_manager.register(asset_id);
    }

    /// 注册资源依赖关系
    ///
    /// 当资源A依赖资源B时，B变更会触发A的重载
    pub fn register_dependency(&self, asset_id: AssetId, dependency_id: AssetId) {
        let mut dependency_graph = self.dependency_graph.lock();
        dependency_graph.add_dependency(asset_id, dependency_id);
    }

    /// 注册资源重载回调
    pub fn register_callback<F>(&self, asset_id: AssetId, callback: F)
    where
        F: Fn(&AssetId, &PathBuf, AssetVersion) + Send + Sync + 'static,
    {
        let mut callbacks = self.callbacks.lock();
        callbacks
            .entry(asset_id)
            .or_default()
            .push(Arc::new(callback));
    }

    /// 处理文件变更事件
    pub fn process_events(&self) {
        let events = self.watcher.poll_events();

        for event in events {
            if event.is_created() || event.is_modified() || event.is_deleted() {
                self.handle_file_change(event.path(), event.is_deleted());
            }
        }
    }

    /// 处理文件变更
    fn handle_file_change(&self, path: &PathBuf, deleted: bool) {
        // 查找资源ID
        let path_to_asset = self.path_to_asset.lock();
        let asset_id = match path_to_asset.get(path) {
            Some(id) => *id,
            None => return, // 未注册的文件，忽略
        };
        drop(path_to_asset);

        // 更新版本
        let mut version_manager = self.version_manager.lock();
        let modified_time = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let new_version = version_manager.update(&asset_id, modified_time, None);
        drop(version_manager);

        if let Some(version) = new_version {
            // 触发重载（包括依赖的资源）
            self.trigger_reload_cascade(&asset_id, path, version);
        }
        if deleted {
            self.unregister_asset(&asset_id);
        }
    }

    /// 触发级联重载
    ///
    /// 重载资源及其所有依赖者
    fn trigger_reload_cascade(&self, asset_id: &AssetId, path: &PathBuf, version: AssetVersion) {
        // 收集需要重载的资源（包括依赖者）
        let dependency_graph = self.dependency_graph.lock();
        let mut to_reload = vec![*asset_id];
        to_reload.extend(dependency_graph.get_all_dependents(asset_id));
        drop(dependency_graph);

        // 按拓扑顺序重载
        let callbacks = self.callbacks.lock();
        for reload_id in to_reload {
            if let Some(callback_list) = callbacks.get(&reload_id) {
                for callback in callback_list {
                    callback(&reload_id, path, version);
                }
            }
        }
    }

    /// 获取资源当前版本
    pub fn get_version(&self, asset_id: &AssetId) -> Option<AssetVersion> {
        let version_manager = self.version_manager.lock();
        version_manager.get_version(asset_id)
    }

    /// 移除资源注册
    pub fn unregister_asset(&self, asset_id: &AssetId) {
        let mut version_manager = self.version_manager.lock();
        version_manager.remove(asset_id);

        let mut callbacks = self.callbacks.lock();
        callbacks.remove(asset_id);

        // 从路径映射中移除
        let mut path_to_asset = self.path_to_asset.lock();
        path_to_asset.retain(|_, id| id != asset_id);
        self.dependency_graph.lock().remove_asset(asset_id);
    }
}

#[cfg(test)]
#[cfg(feature = "hot-reload")]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;
    use tempfile::TempDir;

    #[test]
    fn hot_reload_manager_triggers_callbacks() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "initial").unwrap();

        let manager = HotReloadManager::new(temp_dir.path()).unwrap();
        let asset_id = AssetId::new();

        // 注册资源
        manager.register_asset(asset_id, test_file.clone());

        let counter = Arc::new(AtomicUsize::new(0));
        let counter_clone = counter.clone();

        manager.register_callback(asset_id, move |_id, _path, _version| {
            counter_clone.fetch_add(1, Ordering::SeqCst);
        });

        // 清空初始事件
        thread::sleep(Duration::from_millis(100));
        manager.process_events();

        // 修改文件
        fs::write(&test_file, "modified").unwrap();
        thread::sleep(Duration::from_millis(100));

        manager.process_events();

        assert!(counter.load(Ordering::SeqCst) > 0);
    }

    #[test]
    fn hot_reload_manager_handles_dependencies() {
        let temp_dir = TempDir::new().unwrap();
        let texture_file = temp_dir.path().join("texture.png");
        let material_file = temp_dir.path().join("material.mat");

        fs::write(&texture_file, "texture").unwrap();
        fs::write(&material_file, "material").unwrap();

        let manager = HotReloadManager::new(temp_dir.path()).unwrap();
        let texture_id = AssetId::new();
        let material_id = AssetId::new();

        // 注册资源
        manager.register_asset(texture_id, texture_file.clone());
        manager.register_asset(material_id, material_file.clone());

        // 材质依赖纹理
        manager.register_dependency(material_id, texture_id);

        let texture_counter = Arc::new(AtomicUsize::new(0));
        let material_counter = Arc::new(AtomicUsize::new(0));

        let texture_counter_clone = texture_counter.clone();
        let material_counter_clone = material_counter.clone();

        manager.register_callback(texture_id, move |_id, _path, _version| {
            texture_counter_clone.fetch_add(1, Ordering::SeqCst);
        });

        manager.register_callback(material_id, move |_id, _path, _version| {
            material_counter_clone.fetch_add(1, Ordering::SeqCst);
        });

        // 清空初始事件
        thread::sleep(Duration::from_millis(100));
        manager.process_events();

        // 修改纹理文件
        fs::write(&texture_file, "modified texture").unwrap();
        thread::sleep(Duration::from_millis(100));

        manager.process_events();

        // 纹理和材质都应该被重载
        assert!(texture_counter.load(Ordering::SeqCst) > 0);
        assert!(material_counter.load(Ordering::SeqCst) > 0);
    }

    #[test]
    fn hot_reload_manager_version_tracking() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "initial").unwrap();

        let manager = HotReloadManager::new(temp_dir.path()).unwrap();
        let asset_id = AssetId::new();

        manager.register_asset(asset_id, test_file.clone());

        let initial_version = manager.get_version(&asset_id).unwrap();
        assert_eq!(initial_version.get(), 0);

        // 清空初始事件
        thread::sleep(Duration::from_millis(100));
        manager.process_events();

        // 修改文件
        fs::write(&test_file, "modified").unwrap();
        thread::sleep(Duration::from_millis(100));

        manager.process_events();

        let new_version = manager.get_version(&asset_id).unwrap();
        assert!(new_version.get() > initial_version.get());
    }
}
