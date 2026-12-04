//! Scene只提供实际附件描述；Core/Device/BGL/PSO仍沿唯一Graphics Owner。
use super::{program::common, GraphicsProgramRequest, PreparedGraphicsProgram};
use crate::canvas_wgpu::{
    compute::{images, types::*, ComputeError as E},
    scene::SceneRenderer,
};
use std::sync::Arc;
use xor_xsl::shader_module::{ShaderBufferAddressSpace, ShaderModuleResourceKind};

pub(in crate::canvas_wgpu) async fn prepare_scene_post_program(
    scene: &mut SceneRenderer,
    context: Arc<xor_gpu::GpuContext>,
    source: &xor_asset::PostProcessMaterialProgram,
    extent: [u32; 2],
) -> Result<PreparedGraphicsProgram, E> {
    let r = GraphicsProgramRequest {
        vertex_entry: source.vertex_entry().into(),
        fragment_entry: source.fragment_entry().into(),
        overrides: Vec::new(),
        color_format: ComputeTextureFormat::Rgba16Float,
        vertex_layouts: Vec::new(),
        depth: None,
    };
    let mut core = common::compile(&context, source.module(), &r)?;
    for binding in &mut core.bindings {
        if binding.group != 0 {
            return Err(E::Invalid("ScenePost仅G0资源".into()));
        }
        match binding.binding {
            0 | 1 => {
                let descriptor = input_descriptor(&context, extent, binding.binding)?;
                binding.ty = Some(images::texture_binding_type(
                    &binding.kind,
                    &descriptor,
                    view(),
                )?);
            }
            2 if matches!(
                binding.kind,
                ShaderModuleResourceKind::Buffer {
                    address_space: ShaderBufferAddressSpace::Uniform,
                    layout: xor_xsl::shader_module::ShaderBufferLayout {
                        minimum_size: Some(48),
                        runtime_array_stride: None
                    }
                }
            ) => {}
            _ => {
                return Err(E::Invalid(
                    "ScenePost资源不满足Color0/Depth1/View2合同".into(),
                ));
            }
        }
    }
    if !core.pairs.is_empty() {
        return Err(E::Invalid("ScenePost首片不提供Sampler".into()));
    }
    common::finish(scene, context, &r, core).await
}

fn view() -> ComputeTextureView {
    ComputeTextureView {
        dimension: ComputeTextureViewDimension::D2,
        base_mip: 0,
        mip_count: 1,
        base_layer: 0,
        layer_count: 1,
    }
}
fn input_descriptor(
    context: &xor_gpu::GpuContext,
    [w, h]: [u32; 2],
    binding: u32,
) -> Result<images::TextureDescriptor, E> {
    if w == 0
        || h == 0
        || w > context.device().limits().max_texture_dimension_2d
        || h > context.device().limits().max_texture_dimension_2d
    {
        return Err(E::Invalid("ScenePost真实附件extent无效".into()));
    }
    let format = match binding {
        0 => ComputeTextureFormat::Rgba16Float,
        1 => ComputeTextureFormat::R32Float,
        _ => return Err(E::Invalid("未知ScenePost附件".into())),
    };
    Ok(images::TextureDescriptor {
        dimension: ComputeTextureDimension::D2,
        format,
        extent: [w, h, 1],
        mip_count: 1,
        features: context.format_features(format.gpu()),
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
    })
}
/// 在已分配附件与计划绑定前复核真实描述；格式能力和View规则复用原Graphics核。
pub(in crate::canvas_wgpu) fn validate_scene_post_inputs(
    context: &xor_gpu::GpuContext,
    color: &wgpu::Texture,
    depth: &wgpu::Texture,
    output: &wgpu::Texture,
    extent: [u32; 2],
) -> Result<(), E> {
    input_descriptor(context, extent, 0)?.matches(color)?;
    input_descriptor(context, extent, 1)?.matches(depth)?;
    let mut destination = input_descriptor(context, extent, 0)?;
    destination.usage = wgpu::TextureUsages::COPY_DST
        | wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::COPY_SRC;
    destination.matches(output)?;
    if !color.usage().contains(wgpu::TextureUsages::COPY_SRC)
        || !destination
            .features
            .allowed_usages
            .contains(destination.usage)
    {
        return Err(E::Unsupported(
            "ScenePost实际附件不能执行HDR Copy/渲染/采样".into(),
        ));
    }
    Ok(())
}
