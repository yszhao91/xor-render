//! 冷绑定目录交付后一次收敛容量与延迟族，稳定帧不再统计所有owner。
use super::super::{MaterialBindingPlan, MaterialGpuCache};
impl MaterialGpuCache {
    pub(super) fn finish_batch_plan(&mut self, plan: MaterialBindingPlan) {
        self.coating_pending = self
            .materials
            .values()
            .any(|m| m.coating.is_some() && m.coated_bind_group.is_none());
        self.specular_pending = self
            .materials
            .values()
            .any(|m| m.specular.is_some() && m.specular_bind_group.is_none());
        plan.layers.assert_consumed();
        self.layers.retain(|_, owner| owner.strong_count() != 0);
        self.layers_graph = plan.layers.graph_buffers();
        self.layers_layout = plan.layers.layout().clone();
        self.layers_pending = self.materials.iter().any(|(key, m)| {
            key.lightmap().is_none()
                && m.layers.is_some()
                && (m.layers_opaque_bind_group.is_none()
                    || (m.glass.is_some() && m.layers_bind_group.is_none()))
        });
        self.lightmap_pending = self.materials.iter().any(|(key, m)| {
            key.lightmap().is_some()
                && (m.lightmap_opaque_bind_group.is_none()
                    || (key.glass() && m.lightmap_bind_group.is_none()))
        });
        plan.glass.assert_consumed();
        self.glass.retain(|_, owner| owner.strong_count() != 0);
        self.glass_graph = plan.glass.graph_buffers();
        self.glass_layout = plan.glass.layout().clone();
        self.glass_pending = self
            .materials
            .values()
            .any(|m| m.glass.is_some() && m.glass_bind_group.is_none());
        plan.specular.assert_consumed();
        self.specular.retain(|_, owner| owner.strong_count() != 0);
        self.specular_layout = plan.specular.layout().clone();
        plan.assert_consumed();
        plan.coating.assert_consumed();
        self.sampling.retain(|_, owner| owner.strong_count() != 0);
        self.sampling_layout = plan.sampling_layout().clone();
        self.coating.retain(|_, owner| owner.strong_count() != 0);
        self.coating_layout = plan.coating.layout().clone();
        self.sampling_capacity = self.sampling_layout.len() as u64 * 288
            + self.coating_layout.len() as u64 * 176
            + self.specular_layout.len() as u64 * 128
            + self.glass_layout.len() as u64 * 128
            + self.layers_layout.len() as u64 * 176;
        self.refresh_terrain_capacity();
        self.refresh_control_capacity();
    }
}
