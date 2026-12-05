use std::future::Future;
use std::path::Path;
use xor_base::XorResult;

/// 中文说明：ResourceLoader trait 定义资源加载器接口。
pub trait ResourceLoader: Send + Sync {
    /// 中文说明：加载器支持的文件扩展名。
    fn extensions(&self) -> &[&str];

    /// 中文说明：同步加载资源。
    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>>;

    /// 原生默认实现使用后台文件IO；浏览器宿主应读取URL/File字节后调用原解码入口。
    #[cfg(not(target_arch = "wasm32"))]
    fn load_async(&self, path: &Path) -> impl Future<Output = XorResult<Vec<u8>>> + Send {
        // 默认实现：在异步上下文中调用同步加载
        let path = path.to_path_buf();
        async move {
            tokio::task::spawn_blocking(move || {
                std::fs::read(&path).map_err(|e| xor_base::XorError::message(e.to_string()))
            })
            .await
            .map_err(|e| xor_base::XorError::message(e.to_string()))?
        }
    }

    /// 浏览器允许覆盖为非Send的Fetch/JS Future；默认不伪造本机文件系统。
    #[cfg(target_arch = "wasm32")]
    fn load_async(&self, _path: &Path) -> impl Future<Output = XorResult<Vec<u8>>> {
        async {
            Err(xor_base::XorError::message(
                "浏览器不支持默认本机文件加载；由宿主提供Fetch/File字节输入",
            ))
        }
    }
}
