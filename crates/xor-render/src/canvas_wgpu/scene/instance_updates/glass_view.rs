//! 玻璃只借已准入k条实例写，不复制第二个transform权威。
use super::{DeltaInstancePlan, FullInstancePlan};
use crate::canvas_wgpu::scene::mesh::SceneInstance;
impl FullInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn glass_instance_writes(&self) -> &[(u32, SceneInstance)] {
        &self.changes.writes
    }
    pub(in crate::canvas_wgpu::scene) fn glass_material_writes(
        &self,
    ) -> &[(u32, super::super::materials::MaterialParameters)] {
        &self.changes.materials
    }
}
impl DeltaInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn glass_instance_writes(&self) -> &[(u32, SceneInstance)] {
        &self.changes.writes
    }
    pub(in crate::canvas_wgpu::scene) fn glass_material_writes(
        &self,
    ) -> &[(u32, super::super::materials::MaterialParameters)] {
        &self.changes.materials
    }
}
