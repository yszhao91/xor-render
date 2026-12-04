//! 实际Device回调的有界首故障；不持Context/Device，避免生命周期环。
use std::{
    error::Error,
    fmt,
    sync::{Arc, Mutex},
};

/// 原wgpu回调原因；只表示设备失效，不能作为提交/GPU完成证明。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuDeviceLostInfo {
    reason: wgpu::DeviceLostReason,
    message: String,
}
impl GpuDeviceLostInfo {
    /// wgpu报告的真实原因；Destroyed是主动销毁，不冒充驱动故障。
    pub fn reason(&self) -> wgpu::DeviceLostReason {
        self.reason
    }
    /// 首个回调原始消息的UTF-8有界前缀（最多8192字节）。
    pub fn message(&self) -> &str {
        &self.message
    }
}
impl fmt::Display for GpuDeviceLostInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GPU设备已失效（{:?}）：{}", self.reason, self.message)
    }
}
impl Error for GpuDeviceLostInfo {}

type Wakeup = Arc<dyn Fn() + Send + Sync>;
#[derive(Default)]
pub(crate) struct DeviceLossState {
    inner: Mutex<LossCell>,
}
#[derive(Default)]
struct LossCell {
    first: Option<GpuDeviceLostInfo>,
    wakeup: Option<Wakeup>,
}
impl DeviceLossState {
    pub(crate) fn record(&self, reason: wgpu::DeviceLostReason, message: String) {
        let mut end = message.len().min(8192);
        while !message.is_char_boundary(end) {
            end -= 1;
        }
        // 复制有界前缀，不能truncate后仍常驻原来任意大的String容量。
        let message = message[..end].to_owned();
        let wakeup = {
            let mut cell = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            if cell.first.is_some() {
                return;
            }
            cell.first = Some(GpuDeviceLostInfo { reason, message });
            cell.wakeup.clone()
        };
        // 不在私有锁内调用宿主；唤醒只安排原事件循环，不执行恢复或GPU操作。
        if let Some(wakeup) = wakeup {
            wakeup();
        }
    }
    pub(crate) fn snapshot(&self) -> Option<GpuDeviceLostInfo> {
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .first
            .clone()
    }
    pub(crate) fn set_wakeup(&self, wakeup: Wakeup) {
        let lost = {
            let mut cell = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            cell.wakeup = Some(wakeup.clone());
            cell.first.is_some()
        };
        if lost {
            wakeup();
        }
    }
}

impl crate::GpuContext {
    /// 同一工厂设备的首故障快照；正常查询不创建GPU对象或重置历史。
    pub fn device_loss(&self) -> Option<GpuDeviceLostInfo> {
        self.device_loss.snapshot()
    }
    /// 已知失效后不允许新业务准入或共同提交；异步回调仍有提交后到达边界。
    pub fn ensure_available(&self) -> Result<(), GpuDeviceLostInfo> {
        self.device_loss().map_or(Ok(()), Err)
    }
    /// 安装原宿主的单个唤醒器；只捕获Weak窗口，不能捕获Context强引用。
    pub fn set_device_loss_wakeup(&self, wakeup: impl Fn() + Send + Sync + 'static) {
        self.device_loss.set_wakeup(Arc::new(wakeup));
    }
}
#[cfg(test)]
mod tests;
