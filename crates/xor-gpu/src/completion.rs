//! 真实GPU完成回调的目标平台边界，不创建第二提交队列或轮询器。
//!
//! wgpu 29.0.3公开Queue/CommandEncoder入口要求Send，但Web dispatch本来允许非Send。
//! 这里不修改wgpu或断言Web句柄可跨线程：原生直连，浏览器只跨该入口传一次性信号。

#[cfg(any(target_arch = "wasm32", test))]
mod local;
#[cfg(any(target_arch = "wasm32", test))]
mod submitted_work;
#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
pub use submitted_work::GpuWorkCompletionError;

/// 在当前队列此前提交的工作完成后执行回调；保持wgpu原生轮询/设备丢失语义。
///
/// 原生仍要求Send，直接交给原wgpu入口。浏览器在原页面执行线程的微任务执行：
/// 回调捕获的资源可多留一个微任务，但不会在实际完成通知前释放。
/// 本回调不证明GPU执行成功；读回/发布方仍必须核对设备丢失和原验证结果。
pub fn on_queue_work_done(
    queue: &wgpu::Queue,
    callback: impl FnOnce() + wgpu::WasmNotSend + 'static,
) {
    queue.on_submitted_work_done(adapt(callback));
}

/// 为此编码器登记实际完成回调，随原命令一起提交或取消。
///
/// 编码器或完成的命令缓冲未提交便被丢弃时，只释放捕获对象，绝不调用完成正文；
/// 浏览器的释放最多延至微任务，故原取消守卫与资源租约必须由closure自身持有。
pub fn on_encoder_work_done(
    encoder: &wgpu::CommandEncoder,
    callback: impl FnOnce() + wgpu::WasmNotSend + 'static,
) {
    encoder.on_submitted_work_done(adapt(callback));
}

#[cfg(not(target_arch = "wasm32"))]
fn adapt(callback: impl FnOnce() + Send + 'static) -> impl FnOnce() + Send + 'static {
    callback
}

#[cfg(target_arch = "wasm32")]
fn adapt(callback: impl FnOnce() + 'static) -> impl FnOnce() + Send + 'static {
    let (signal, completion) = local::pair(callback);
    wasm_bindgen_futures::spawn_local(completion);
    signal
}
