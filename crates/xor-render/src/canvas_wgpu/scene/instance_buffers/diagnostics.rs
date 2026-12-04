//! 原Storage owner的有界诊断投影；不保留第二槽位或参数副本。
use super::InstanceBuffers;
impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn probe_material_row(
        &self,
        draw: u32,
    ) -> Option<(u32, super::super::materials::MaterialParameters)> {
        match self {
            Self::SceneTables(tables) => tables.probe_material_row(draw),
            Self::Attributes { .. } => None,
        }
    }
}
