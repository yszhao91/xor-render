//! 按单个真实程序生成专用表面；纹理掩码保留原15槽，不承担程序身份。
mod control;
mod expression;
mod fields;
mod generate;
mod graph;
mod height_group;
mod mask;
pub(in crate::canvas_wgpu::scene) use mask::{mask_source, program_has_mask};
mod native;
mod optics;
mod patch;
#[cfg(feature = "gpu-diagnostics")]
pub(super) mod probe;
mod reachability;
mod sampling;
mod shader;
pub(in crate::canvas_wgpu::scene) use shader::ProgramShaderSource;
mod terrain;
mod terrain_group_shader;
mod terrain_groups;
mod terrain_layers;
mod terrain_schedule;
mod terrain_usage;
pub(in crate::canvas_wgpu::scene) use control::generate_controlled_one;
pub(in crate::canvas_wgpu::scene) use generate::{generate_one, program_affects_surface};
pub(in crate::canvas_wgpu::scene) use sampling::append_bindings as append_sampling_bindings;

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene) enum ProgramConsumer {
    Main,
    SurfaceRoughness,
}

/// 生成结果已经是唯一程序的uniform调用，不再存全目录dispatch或切片范围。
pub(in crate::canvas_wgpu::scene) struct ProgramShaderPatch {
    declarations: String,
    prelude: String,
    has_mask: bool,
    native: Option<(
        [u8; 32],
        std::sync::Arc<xor_xsl::native_wgsl::SurfaceHostBindings>,
    )>,
}
