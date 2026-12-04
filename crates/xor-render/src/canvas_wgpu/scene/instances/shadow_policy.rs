//! 投影目录需求缓存；冷装配计数一次，局部计划只在变化来源上更新。
use super::{InstanceChanges, InstanceRecord, PersistentInstances};

impl InstanceRecord {
    pub(super) fn opt_in_counted(&self) -> bool {
        let policy = self.state.shadow_caster_policy;
        policy.is_opt_in()
            && policy.keeps_geometry(self.visible, self.renderable, self.casts_shadow)
    }
}

impl PersistentInstances {
    pub(in crate::canvas_wgpu::scene) const fn shadow_caster_opt_in_count(&self) -> usize {
        self.shadow_caster_opt_in_count
    }
}

impl InstanceChanges {
    /// 未来总数属于本次只读计划；拒绝或取消不会提前发布到缓存。
    pub(in crate::canvas_wgpu::scene) const fn shadow_caster_opt_in_count(&self) -> usize {
        self.shadow_caster_opt_in_count
    }
}
