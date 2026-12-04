//! 用已有oneshot区分真实完成与未提交取消；无全局注册表、额外GPU资源或热轮询。
use std::future::Future;

pub(super) fn pair(
    callback: impl FnOnce() + 'static,
) -> (
    impl FnOnce() + Send + 'static,
    impl Future<Output = ()> + 'static,
) {
    let (sender, receiver) = futures_channel::oneshot::channel::<()>();
    let signal = move || {
        // 只有原wgpu真正调用完成回调时发送；未提交Drop只关闭通道。
        let _ = sender.send(());
    };
    let completion = async move {
        if receiver.await.is_ok() {
            callback();
        }
        // 取消只析构原closure；其中的上传取消守卫仍执行其原Drop合同。
    };
    (signal, completion)
}
