//! G2 binding6保持原64B前缀；304B仅局部探针族创建，不增加dynamic uniform。
use crate::{
    canvas_scene::{CanvasReflectionProbeVolume, CanvasSceneReflectionProbe},
    canvas_wgpu::CanvasRenderError,
    production::EnvironmentParameters,
};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu) struct ProbeRow {
    pub world_to_probe: [[f32; 4]; 3],
    pub capture_radius: [f32; 4],
    pub half_extents_blend: [f32; 4],
    pub intensity_max_lod: [f32; 4],
    pub shape_layer_ready: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu) struct ProbeParameters {
    pub environment: EnvironmentParameters,
    pub header: [u32; 4],
    pub probes: [ProbeRow; 2],
}

impl ProbeRow {
    /// Ready与源纹理在同一纯计划固定；不能把新placement拼到尚未发布的旧source。
    pub(in crate::canvas_wgpu::scene) fn new(
        probe: &CanvasSceneReflectionProbe,
        ready: bool,
        max_lod: f32,
    ) -> Result<Self, CanvasRenderError> {
        let rows = probe
            .world_to_probe_rows()
            .map_err(|e| CanvasRenderError::InvalidEnvironment { reason: e.reason })?;
        if !max_lod.is_finite() || max_lod < 0.0 {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "探针实际LOD非法",
            });
        }
        let (shape, extent, radius) = match probe.volume {
            CanvasReflectionProbeVolume::Box { half_extents } => (0, half_extents, 0.0),
            CanvasReflectionProbeVolume::Sphere { radius } => (1, [radius; 3], radius),
        };
        Ok(Self {
            world_to_probe: rows,
            capture_radius: [
                probe.capture_offset[0],
                probe.capture_offset[1],
                probe.capture_offset[2],
                radius,
            ],
            half_extents_blend: [extent[0], extent[1], extent[2], probe.blend_distance],
            intensity_max_lod: [probe.intensity, max_lod, 0.0, 0.0],
            shape_layer_ready: [
                shape,
                probe.receiver_mask.bits(),
                u32::from(ready && probe.enabled),
                0,
            ],
        })
    }
}
