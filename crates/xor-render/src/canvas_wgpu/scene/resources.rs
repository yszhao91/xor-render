//! 场景缓冲、纹理与帧附件的增量资源管理。

mod assets;
pub(in crate::canvas_wgpu::scene) use assets::cpu_lod_error;
pub(in crate::canvas_wgpu::scene) use assets::plan_cpu_lods;
pub(super) mod buffers;
pub(super) mod geometry_budget;
pub(super) mod geometry_pages;
mod scene_update;
mod scene_upload;
mod targets;
mod texture_residency;
mod texture_streaming;
pub(in crate::canvas_wgpu) use assets::AssetUploadPlan;
pub(in crate::canvas_wgpu) use scene_update::{
    PlannedSceneCapacityView, SceneUpdatePlan, SceneUpdateRequest,
};
pub(in crate::canvas_wgpu) use scene_upload::{SceneResourceBase, SceneResourcePlan};
pub(in crate::canvas_wgpu) use targets::TargetFramePlan;
pub(in crate::canvas_wgpu) use texture_residency::MaterialTextureUploadPlan;
pub(in crate::canvas_wgpu) use texture_streaming::TextureStreamingFrameBudget;

use super::{SceneLighting, SceneRenderer};
use crate::canvas_scene::CanvasSceneSnapshot;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn update_lighting(&mut self, scene: &CanvasSceneSnapshot) {
        self.lighting = SceneLighting::from_snapshot(scene, self.bounds.root());
        self.active_lights = scene
            .lights
            .iter()
            .filter(|light| light.enabled && light.intensity > 0.0)
            .count() as u32;
        if !self.config.default_directional_light_when_empty && self.active_lights == 0 {
            self.lighting.directional_radiance = [0.0; 4];
        }
        self.pending_resource_updates.lighting_updated = true;
    }
}

#[cfg(test)]
mod tests;
