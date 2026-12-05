//! 用已有oneshot区分真实完成与未提交取消；无全局注册表、额外GPU资源或热轮询。
use std::future::Future;

pub(super) fn pair(
    callback: impl FnOnce() + 'static,
) -> (
    impl FnOnce() + Send + 'static,
    impl Future<Output = ()> + 'static,
) {
    let (signal, receiver) = notification();
    let completion = async move {
        if receiver.await.is_ok() {
            callback();
        }
        // 取消只析构原closure；其中的上传取消守卫仍执行其原Drop合同。
    };
    (signal, completion)
}

/// 相同的一次性信号供回调适配与异步等待复用；取消不能伪装成完成。
pub(super) fn notification() -> (
    impl FnOnce() + Send + 'static,
    futures_channel::oneshot::Receiver<()>,
) {
    let (sender, receiver) = futures_channel::oneshot::channel();
    (
        move || {
            let _ = sender.send(());
        },
        receiver,
    )
}
