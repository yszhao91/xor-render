//! 纯实例计划向整帧准入提供未来投影目录需求；不重新扫描来源快照。
use super::{DeltaInstancePlan, FullInstancePlan};

impl FullInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn shadow_caster_opt_in_count(&self) -> usize {
        self.changes.shadow_caster_opt_in_count()
    }
}

impl DeltaInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn shadow_caster_opt_in_count(&self) -> usize {
        self.changes.shadow_caster_opt_in_count()
    }
}
