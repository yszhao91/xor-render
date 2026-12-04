use std::sync::{Arc, Mutex};
use xor_base::XorResult;

/// 中文说明：LoadingState 表示资源加载状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadingState {
    /// 中文说明：未开始加载。
    NotStarted,
    /// 中文说明：正在加载。
    Loading,
    /// 中文说明：加载成功。
    Loaded,
    /// 中文说明：加载失败。
    Failed(String),
}

/// 中文说明：LoadingHandle 用于追踪资源加载状态。
#[derive(Clone)]
pub struct LoadingHandle {
    state: Arc<Mutex<LoadingState>>,
}

impl LoadingHandle {
    /// 中文说明：创建新的加载句柄。
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(LoadingState::NotStarted)),
        }
    }

    /// 中文说明：获取当前加载状态。
    pub fn state(&self) -> LoadingState {
        self.state.lock().unwrap().clone()
    }

    /// 中文说明：设置加载状态为正在加载。
    pub fn set_loading(&self) {
        *self.state.lock().unwrap() = LoadingState::Loading;
    }

    /// 中文说明：设置加载状态为已加载。
    pub fn set_loaded(&self) {
        *self.state.lock().unwrap() = LoadingState::Loaded;
    }

    /// 中文说明：设置加载状态为失败。
    pub fn set_failed(&self, error: String) {
        *self.state.lock().unwrap() = LoadingState::Failed(error);
    }

    /// 中文说明：检查是否加载完成。
    pub fn is_loaded(&self) -> bool {
        matches!(self.state(), LoadingState::Loaded)
    }

    /// 中文说明：检查是否加载失败。
    pub fn is_failed(&self) -> bool {
        matches!(self.state(), LoadingState::Failed(_))
    }
}

impl Default for LoadingHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// 中文说明：AsyncLoader 提供异步加载资源的能力。
pub struct AsyncLoader {
    #[cfg(not(target_arch = "wasm32"))]
    runtime: tokio::runtime::Runtime,
}

impl AsyncLoader {
    /// 中文说明：创建新的异步加载器。
    pub fn new() -> XorResult<Self> {
        #[cfg(target_arch = "wasm32")]
        return Err(xor_base::XorError::message(
            "浏览器没有内置资源后台线程池；异步IO由宿主提供，CPU重任务须真实Web Worker执行器",
        ));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let runtime = tokio::runtime::Runtime::new()
                .map_err(|e| xor_base::XorError::message(e.to_string()))?;
            Ok(Self { runtime })
        }
    }

    /// 中文说明：异步加载资源。
    pub fn load<F, T>(&self, handle: LoadingHandle, loader: F) -> XorResult<()>
    where
        F: FnOnce() -> XorResult<T> + Send + 'static,
        T: Send + 'static,
    {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = loader;
            let error = "浏览器不支持原生后台闭包加载，不在页面线程伪同步执行";
            handle.set_failed(error.to_owned());
            return Err(xor_base::XorError::message(error));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            handle.set_loading();
            let handle_clone = handle.clone();

            self.runtime.spawn(async move {
                match loader() {
                    Ok(_) => handle_clone.set_loaded(),
                    Err(e) => handle_clone.set_failed(e.to_string()),
                }
            });

            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for AsyncLoader {
    fn default() -> Self {
        Self::new().expect("Failed to create AsyncLoader")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_handle_state_transitions() {
        let handle = LoadingHandle::new();
        assert_eq!(handle.state(), LoadingState::NotStarted);

        handle.set_loading();
        assert_eq!(handle.state(), LoadingState::Loading);

        handle.set_loaded();
        assert_eq!(handle.state(), LoadingState::Loaded);
        assert!(handle.is_loaded());
    }

    #[test]
    fn loading_handle_failure() {
        let handle = LoadingHandle::new();
        handle.set_failed("test error".to_string());
        assert!(handle.is_failed());
        assert_eq!(
            handle.state(),
            LoadingState::Failed("test error".to_string())
        );
    }
}
