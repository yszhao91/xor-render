//! 有界pass只投影真实资源/次序；不创建GPU对象，基础形状与权限复用原Compute核。
use super::super::{
    images, layout,
    request::{self, BindingShape, BoundResource, RequestShape},
    ComputeError as E, ComputeTextureDimension, ComputeTextureFormat,
};
use super::{draws, owner::PreparedGraphicsProgram, GraphicsSequenceRequest};
use crate::canvas_wgpu::scene::targets::{AttachmentKey, AttachmentRole};
pub(super) struct Shape {
    pub resource: RequestShape,
    pub bindings: Vec<Vec<BindingShape>>,
    pub targets: Vec<usize>,
    pub scissors: Vec<[u32; 4]>,
    pub clears: Vec<[f64; 4]>,
    pub depths: Vec<Option<usize>>,
    pub depth_clears: Vec<Option<f32>>,
    pub draws: Vec<Vec<draws::Draw>>,
    pub attachment_roles: Vec<AttachmentRole>,
}
pub(super) fn validate(
    programs: &[PreparedGraphicsProgram],
    r: &GraphicsSequenceRequest<'_>,
    context: &xor_gpu::GpuContext,
) -> Result<Shape, E> {
    let q = r.resources;
    if r.passes.is_empty()
        || r.passes.len() > 64
        || programs.len() != r.passes.len()
        || q.textures.len() != r.passes.len()
        || r.readback.len() > 16
    {
        return Err(E::Invalid(
            "图形1..64 pass/Prepared/附件长度必须一致，读回最多16项".into(),
        ));
    }
    let mut attachment_roles = (0..q.textures.len())
        .map(|i| AttachmentRole::Author(i as u16))
        .collect::<Vec<_>>();
    let mut depths = vec![None; programs.len()];
    for (i, p) in programs.iter().enumerate() {
        if p.owner.depth.is_some() {
            depths[i] = Some(attachment_roles.len());
            attachment_roles.push(AttachmentRole::AuthorDepth(i as u16));
        }
    }
    if attachment_roles.len() > 64 {
        return Err(E::Invalid(
            "图形颜色+深度附件合计超过原Target池64项限额".into(),
        ));
    }
    let first = &q.textures[0];
    let extent = first.extent;
    for t in q.textures {
        if t.extent != extent
            || t.dimension != ComputeTextureDimension::D2
            || extent[2] != 1
            || !matches!(
                t.format,
                ComputeTextureFormat::Rgba16Float | ComputeTextureFormat::Rgba8Unorm
            )
            || t.mips.len() != 1
            || !t.mips[0].is_empty()
        {
            return Err(E::Invalid(
                "首图形片仅同extent D2单mip/样本1附件，无伪CPU初始化".into(),
            ));
        }
    }
    let images = images::ImageShapes::new(q, context)?;
    let (buffers, buffer_bytes) = request::buffer_shapes(q, &context.device().limits(), false)?;
    let depth_bytes = AttachmentKey::d2(
        [extent[0], extent[1]],
        wgpu::TextureFormat::Depth32Float,
        1,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    )
    .logical_bytes()?
    .checked_mul(depths.iter().flatten().count() as u64)
    .ok_or_else(|| E::Invalid("depth附件联合字节溢出".into()))?;
    if buffer_bytes
        .checked_add(images.bytes)
        .and_then(|n| n.checked_add(depth_bytes))
        .is_none_or(|n| n > 16 << 20)
    {
        return Err(E::Invalid("图形Buffer+颜色+深度附件超过原16MiB政策".into()));
    }
    let mut bindings: Vec<Vec<BindingShape>> = (0..programs.len()).map(|_| Vec::new()).collect();
    let mut targets = vec![0usize; programs.len()];
    let mut scissors = vec![[0; 4]; programs.len()];
    let mut clears = vec![[0.; 4]; programs.len()];
    let mut produced = Vec::new();
    let mut depth_clears = vec![None; programs.len()];
    let mut draws = Vec::new();
    let mut draw_count = 0usize;
    for (index, pass) in r.passes.iter().enumerate() {
        match (programs[index].owner.depth, pass.depth_clear) {
            (None, None) => {}
            (Some(_), Some(d)) if d.is_finite() && (0.0..=1.0).contains(&d) => {
                depth_clears[index] = Some(d)
            }
            _ => {
                return Err(E::Invalid(
                    "Depth32Float状态与有限0..1 depth_clear必须成对".into(),
                ))
            }
        }
        draw_count = draw_count
            .checked_add(pass.draws.len())
            .ok_or_else(|| E::Invalid("draw目录溢出".into()))?;
        if draw_count > 1024 {
            return Err(E::Invalid("首图形片实际draw总数超过1024项".into()));
        }
        draws.push(
            pass.draws
                .iter()
                .map(|d| draws::validate(&programs[index].owner.vertex_layouts, d, &buffers))
                .collect::<Result<Vec<_>, _>>()?,
        );
        let (target, t) = images.texture(pass.target_slot)?;
        if produced.contains(&target) || t.format != programs[index].owner.format {
            return Err(E::Invalid("附件重复写或format与Prepared不同".into()));
        }
        targets[index] = target;
        clears[index] = pass.clear;
        if !pass.clear.into_iter().all(f64::is_finite) {
            return Err(E::Invalid("clear颜色非有限".into()));
        }
        let rect = pass.scissor.unwrap_or([0, 0, extent[0], extent[1]]);
        if rect[2] == 0
            || rect[3] == 0
            || rect[0].checked_add(rect[2]).is_none_or(|n| n > extent[0])
            || rect[1].checked_add(rect[3]).is_none_or(|n| n > extent[1])
        {
            return Err(E::Invalid("physical scissor越界或为空".into()));
        }
        scissors[index] = rect;
        layout::recheck_bindings(
            &programs[index].owner.bindings,
            &programs[index].owner.sampling_pairs,
            &pass.bindings,
            q,
            &images,
        )?;
        bindings[index] = request::binding_shapes(
            &programs[index].owner.bindings,
            &pass.bindings,
            q,
            &context.device().limits(),
            &buffers,
            &images,
            false,
        )?;
        for b in &bindings[index] {
            if let BoundResource::Texture {
                index: input, view, ..
            } = b.resource
            {
                if view.dimension != super::super::ComputeTextureViewDimension::D2
                    || view.base_mip != 0
                    || view.mip_count != 1
                    || view.base_layer != 0
                    || view.layer_count != 1
                {
                    return Err(E::Unsupported("首图形片仅整张D2附件view".into()));
                }
                if !produced.contains(&input) {
                    return Err(E::Invalid("同pass附件读写冲突或读取尚未生成纹理".into()));
                }
            }
        }
        produced.push(target);
    }
    for i in 0..buffers.len() {
        if !bindings
            .iter()
            .flatten()
            .any(|b| b.buffer_index() == Some(i))
            && !draws.iter().flatten().any(|d| d.uses_buffer(i))
        {
            return Err(E::Invalid("图形buffer没有真实绑定用途".into()));
        }
    }
    for i in 0..images.samplers.len() {
        if !bindings
            .iter()
            .flatten()
            .any(|b| matches!(b.resource,BoundResource::Sampler{index:j}if i==j))
        {
            return Err(E::Invalid("图形sampler没有真实绑定用途".into()));
        }
    }
    let (image_reads, gpu, cpu) =
        images::read_ranges(&images, r.readback, 0, &context.device().limits())?;
    let resource = RequestShape {
        buffers,
        bindings: Vec::new(),
        reads: Vec::new(),
        buffer_bytes,
        readback_gpu_bytes: gpu,
        readback_cpu_bytes: cpu as usize,
        no_work: false,
        images,
        image_reads,
    };
    Ok(Shape {
        resource,
        bindings,
        targets,
        scissors,
        clears,
        depths,
        depth_clears,
        draws,
        attachment_roles,
    })
}
/// 构造每pass采样view时只借原视图验证后的attachment Owner。
pub(super) fn views(
    bindings: &[BindingShape],
    targets: &[std::sync::Arc<crate::canvas_wgpu::scene::targets::AttachmentAllocation>],
) -> Vec<wgpu::TextureView> {
    bindings
        .iter()
        .filter_map(|b| {
            if let BoundResource::Texture { index, view, .. } = b.resource {
                Some(
                    targets[index]
                        .texture()
                        .create_view(&wgpu::TextureViewDescriptor {
                            dimension: Some(match view.dimension {
                                super::super::ComputeTextureViewDimension::D2 => {
                                    wgpu::TextureViewDimension::D2
                                }
                                _ => unreachable!("D2附件已通过原view资格"),
                            }),
                            base_mip_level: view.base_mip,
                            mip_level_count: Some(view.mip_count),
                            base_array_layer: view.base_layer,
                            array_layer_count: Some(view.layer_count),
                            usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
                            ..Default::default()
                        }),
                )
            } else {
                None
            }
        })
        .collect()
}
