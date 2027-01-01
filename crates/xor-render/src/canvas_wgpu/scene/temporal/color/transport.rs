//! 云光程只从已提交的完整积分读取。参考帧与重建帧交替，取消帧不推进相位。
use super::abi::TemporalColorUniform;
use super::CloudHistory;

pub(in crate::canvas_wgpu::scene) fn enabled() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::var("XOR_RENDER_CLOUD_HISTORY").as_deref() == Ok("1"))
}

// 首帧、切镜、资源修订和云层变化由上游视图与颜色合同先行拒绝。
// 限制中面近似的平移误差。相机及风相位的单位是 m，日向和地表参数无量纲。
pub(super) fn reusable(
    current: CloudHistory,
    old: CloudHistory,
    view: &TemporalColorUniform,
) -> bool {
    view.flags[0] != 0
        && view.flags[3] == 2
        && current.flash == 0.
        && old.flash == 0.
        && current.steps == old.steps
        && current.sun[1].is_sign_positive() == old.sun[1].is_sign_positive()
        && current
            .sun
            .iter()
            .zip(old.sun)
            .all(|(a, b)| (a - b).abs() <= 0.0005)
        && current
            .surface
            .iter()
            .zip(old.surface)
            .all(|(a, b)| (a - b).abs() <= 0.001)
        && current
            .eye_m
            .iter()
            .zip(old.eye_m)
            .all(|(a, b)| (a - b).abs() <= 0.5)
        && view.previous_host[..3].iter().all(|d| d.abs() <= 2.)
}

#[cfg(test)]
impl super::super::snapshot::TemporalState {
    /// 返回最近一次真实提交是否可供重建。多视图及未启用时没有光程历史。
    pub(in crate::canvas_wgpu::scene) fn cloud_reference(&self) -> Option<bool> {
        let last = self.submitted.last.lock().unwrap();
        let color = last.as_ref()?.snapshot.color.as_ref()?;
        color.transport.as_ref().map(|_| color.traced)
    }
}
