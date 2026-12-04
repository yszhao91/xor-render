//! 与原初始化同次的真实能力事实；不建立第二状态或设备gate。
use crate::production::{
    ProductionFrameDiagnostics, ProductionRendererConfig, RendererCapabilities,
};
pub(super) fn snapshot(
    device: &wgpu::Device,
    config: ProductionRendererConfig,
    flags: [bool; 5],
    degradations: Vec<String>,
) -> ProductionFrameDiagnostics {
    let [gpu_timestamps, visibility_enabled, lod_enabled, multi_draw_enabled, spatial_enabled] =
        flags;
    ProductionFrameDiagnostics {
        gpu_timing: if gpu_timestamps {
            crate::production::GpuTimingStatus::Pending
        } else {
            crate::production::GpuTimingStatus::Unavailable
        },
        capabilities: RendererCapabilities {
            hdr_format: "Rgba16Float".into(),
            shadows: config.shadows_enabled(),
            bloom: config.bloom.enabled,
            gpu_timestamps,
            gpu_visibility: visibility_enabled,
            gpu_mesh_lod: lod_enabled,
            gpu_multi_draw: multi_draw_enabled,
            gpu_multi_draw_count: false,
            multi_draw_count_max_commands: 0,
            gpu_spatial_visibility: spatial_enabled,
            instance_data_access: if super::super::instance_binding::storage_instances(device) {
                "storage_buffer".into()
            } else {
                "vertex_attributes".into()
            },
            instance_abi_version: if super::super::instance_binding::storage_instances(device) {
                11
            } else {
                7
            },
            scene_uniform_abi_version: super::super::parameters::SCENE_PARAMS_ABI_VERSION,
            hdr_encoding_version: 2,
            material_parameter_abi_version:
                super::super::materials::MaterialParameters::ABI_VERSION,
            material_sampling_abi_version: 3,
            degradations,
        },
        ..ProductionFrameDiagnostics::default()
    }
}
