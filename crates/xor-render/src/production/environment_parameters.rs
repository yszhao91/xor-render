//! Fragment间接光64B ABI；独立于480B SceneParams与Cook参数，矩阵采用三次dot行语义。
use crate::canvas_scene::{CanvasEnvironmentError, CanvasSceneEnvironment};
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EnvironmentParameters {
    pub world_to_environment: [[f32; 4]; 3],
    /// x强度、y最大LOD、z模式整数的精确f32编码、w保留0。
    pub intensity_max_lod_mode: [f32; 4],
}
impl EnvironmentParameters {
    pub fn new(
        input: &CanvasSceneEnvironment,
        max_lod: f32,
    ) -> Result<Self, CanvasEnvironmentError> {
        if !max_lod.is_finite() || max_lod < 0.0 {
            return Err(CanvasEnvironmentError::InvalidMaxLod);
        }
        let world_to_environment = input.world_to_environment_rows()?;
        Ok(Self {
            world_to_environment,
            intensity_max_lod_mode: [input.intensity, max_lod, input.mode as u32 as f32, 0.0],
        })
    }
}
#[cfg(test)]
#[path = "environment_parameters/tests.rs"]
mod tests;
