//! 浏览器真实队列完成等待；不增加队列、轮询器、帧预算或GPU资源。
use crate::GpuDeviceLostInfo;

/// 等待完成的失败原因；完成通知本身不替代原GPU验证和设备有效性。
#[derive(Debug)]
pub enum GpuWorkCompletionError {
    DeviceLost(GpuDeviceLostInfo),
    CallbackCancelled,
}
impl std::fmt::Display for GpuWorkCompletionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceLost(info) => std::fmt::Display::fmt(info, f),
            Self::CallbackCancelled => f.write_str("GPU队列完成通知已取消"),
        }
    }
}
impl std::error::Error for GpuWorkCompletionError {}

#[cfg(target_arch = "wasm32")]
impl crate::GpuContext {
    /// 等待同一来源此前提交的真实工作。浏览器不能用Device::poll阻塞Promise。
    /// 只在背压需要时调用，不在每帧强制CPU/GPU串行；设备失效始终优先返回。
    pub async fn wait_for_submitted_work(&self) -> Result<(), GpuWorkCompletionError> {
        self.ensure_available()
            .map_err(GpuWorkCompletionError::DeviceLost)?;
        let (signal, receiver) = super::local::notification();
        // signal只携Send通知，Context/Device和实际资源始终留在原页面。
        self.queue().on_submitted_work_done(signal);
        let completion = receiver.await;
        finish(completion, self.device_loss())
    }
}

fn finish(
    completion: Result<(), futures_channel::oneshot::Canceled>,
    lost: Option<GpuDeviceLostInfo>,
) -> Result<(), GpuWorkCompletionError> {
    if let Some(info) = lost {
        return Err(GpuWorkCompletionError::DeviceLost(info));
    }
    completion.map_err(|_| GpuWorkCompletionError::CallbackCancelled)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_notification_is_not_completion_and_device_loss_has_priority() {
        let (signal, mut receiver) = super::super::local::notification();
        drop(signal);
        let cancelled = receiver.try_recv().unwrap_err();
        assert!(matches!(
            finish(Err(cancelled), None),
            Err(GpuWorkCompletionError::CallbackCancelled)
        ));
        let state = crate::device_loss::DeviceLossState::default();
        state.record(
            wgpu::DeviceLostReason::Destroyed,
            "CPU资格测试，非真实GPU故障".into(),
        );
        let (signal, mut receiver) = super::super::local::notification();
        drop(signal);
        assert!(matches!(
            finish(Err(receiver.try_recv().unwrap_err()), state.snapshot()),
            Err(GpuWorkCompletionError::DeviceLost(_))
        ));
    }
    #[test]
    fn actual_signal_and_available_source_are_both_required() {
        let (signal, mut receiver) = super::super::local::notification();
        assert_eq!(receiver.try_recv().unwrap(), None);
        signal();
        assert_eq!(receiver.try_recv().unwrap(), Some(()));
        assert!(finish(Ok(()), None).is_ok());
    }
}
