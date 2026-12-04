//! 原生同步兼容边界；浏览器必须把控制权交还事件循环，不能阻塞 Promise。
use super::CanvasRenderError;
use std::future::Future;

pub(super) fn wait_native<T, E: From<CanvasRenderError>>(
    future: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        pollster::block_on(future)
    }
    #[cfg(target_arch = "wasm32")]
    {
        // Future 尚未 poll，不能先修改资源或吞掉异步验证失败。
        drop(future);
        Err(CanvasRenderError::ProgramPreparationFailed {
            stage: "synchronous GPU entry",
            reason: "WebGPU 需要对应的 async 入口；不能在浏览器线程阻塞 GPU 校验".into(),
        }
        .into())
    }
}
