//! Surface借用Main同一物理材质族及资源票据；不建立第二采样算法或纹理缓存。
use super::super::{
    materials::{MaterialBindingKey, MaterialGpuCache},
    pipeline, ScenePipelines,
};
use crate::canvas_wgpu::uploads::FrameUploads;

pub(super) fn family(key: &MaterialBindingKey) -> u8 {
    (pipeline::main_layers::key(key, false) & 143) as u8
}

pub(super) fn layout(
    device: &wgpu::Device,
    p: &ScenePipelines,
    family: u8,
) -> wgpu::BindGroupLayout {
    pipeline::main_layers::surface_material_layout(
        device,
        p.material_quality == crate::production::SpecularAaMode::GeometricAndTexture,
        usize::from(family),
    )
}

/// 原引擎源码的声明段只有一个Owner；不复制ABI字段，也不引入无关光照/BRDF函数。
pub(super) fn source(source: String, family: u8) -> String {
    super::super::material_programs::append_sampling_bindings(source, family)
}

pub(super) fn bind_group<'a>(
    materials: &'a MaterialGpuCache,
    key: &MaterialBindingKey,
    uploads: &mut FrameUploads<'_>,
    family: u8,
) -> &'a wgpu::BindGroup {
    debug_assert_eq!(family, self::family(key));
    if family & 128 != 0 {
        materials.lightmap_bind_group_with_resources(key, uploads, family & 4 != 0)
    } else if family & 8 != 0 {
        materials.surface_layer_bind_group_with_resources(key, uploads, family & 4 != 0)
    } else if family & 4 != 0 {
        materials.glass_bind_group_with_resources(key, uploads)
    } else {
        materials.main_bind_group_with_resources(key, uploads)
    }
}
