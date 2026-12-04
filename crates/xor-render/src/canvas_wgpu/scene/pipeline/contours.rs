//! 基础Opaque/Mask真实来源侧：原PSO事务内按28个有限槽准入，不在draw创建。
mod source;
use super::{raster::SurfacePipelines, ScenePipelines};
use crate::canvas_wgpu::scene::{materials::MaterialBindingKey, SceneRenderer};

#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct ContourPrograms {
    groups: [SurfacePipelines; 7],
    legacy: bool,
    capable: bool,
    shader: Option<wgpu::ShaderModule>,
    base_source: std::sync::Arc<str>,
}
impl ContourPrograms {
    pub(super) fn new(legacy: bool, capable: bool, base_source: std::sync::Arc<str>) -> Self {
        Self {
            groups: std::array::from_fn(|_| SurfacePipelines::empty(legacy)),
            legacy,
            capable,
            shader: None,
            base_source,
        }
    }
    pub(in crate::canvas_wgpu::scene) fn prepared(&self) -> u32 {
        self.groups.iter().enumerate().fold(0, |bits, (i, group)| {
            bits | (u32::from(group.prepared_mask()) << (i * 4))
        })
    }
    pub(in crate::canvas_wgpu::scene) fn missing(&self, requested: u32) -> u32 {
        if self.capable {
            requested & !self.prepared() & 0x0fff_ffff
        } else {
            0
        }
    }
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        count(self.prepared(), self.legacy)
    }
    pub(in crate::canvas_wgpu::scene) fn prepare(
        &self,
        device: &wgpu::Device,
        p: &ScenePipelines,
        slots: u32,
    ) -> Self {
        assert_eq!(slots & self.prepared(), 0);
        let shader = self
            .shader
            .clone()
            .unwrap_or_else(|| source::create(device, p));
        Self {
            legacy: self.legacy,
            capable: self.capable,
            shader: Some(shader.clone()),
            base_source: self.base_source.clone(),
            groups: std::array::from_fn(|i| {
                self.groups[i].prepare_missing_contours(
                    device,
                    &shader,
                    &p.scene_layout,
                    ((slots >> (i * 4)) & 15) as u8,
                    false,
                    p.surface_sample_count(),
                    (i + 1) as u8,
                )
            }),
        }
    }
    pub(in crate::canvas_wgpu::scene) fn publish(&mut self, candidate: Self) {
        assert_eq!(self.legacy, candidate.legacy);
        assert_eq!(self.capable, candidate.capable);
        if self.shader.is_none() {
            self.shader = candidate.shader;
        }
        for (group, new) in self.groups.iter_mut().zip(candidate.groups) {
            group.publish_missing(new);
        }
    }
    pub(in crate::canvas_wgpu::scene) fn get(
        &self,
        mask: u8,
        double: bool,
        mirrored: bool,
        mode: crate::canvas_scene::EnvironmentMode,
    ) -> &wgpu::RenderPipeline {
        assert!((1..=7).contains(&mask));
        self.groups[usize::from(mask - 1)].get(double, mirrored, mode)
    }
}

pub(in crate::canvas_wgpu::scene) fn count(slots: u32, legacy: bool) -> u32 {
    slots.count_ones() * if legacy { 2 } else { 1 }
}

/// 未闭合的特殊材质保持原Surface/LineList；绝不错误绑定基础layout冒充图材质。
pub(in crate::canvas_wgpu::scene) fn eligible_material(key: &MaterialBindingKey) -> bool {
    super::main_layers::key(key, false) == 0
        && key.program_digest().is_none()
        && key.control_key().is_none()
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn base_contour_material(
        &self,
        key: &MaterialBindingKey,
    ) -> bool {
        self.pipelines.contours.capable
            && eligible_material(key)
            && self.local_shadow_lighting_snapshot().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contour_slot_cost_counts_each_actual_handedness_and_legacy_ambient_once() {
        assert_eq!(count(0, false), 0);
        assert_eq!(count(0x0fff_ffff, false), 28);
        assert_eq!(count(0x0fff_ffff, true), 56);
        assert_eq!(count(1 | (4 << 24), false), 2);
    }
}
