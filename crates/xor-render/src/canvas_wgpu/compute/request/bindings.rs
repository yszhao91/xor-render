use super::*;
use xor_xsl::shader_module::ShaderBufferAddressSpace as Space;
pub(in crate::canvas_wgpu::compute) fn shape(
    program: &[BindingLayout],
    r: &ComputeDispatchRequest,
    limits: &wgpu::Limits,
    buffers: &[BufferShape],
    images: &super::super::images::ImageShapes,
    no_work: bool,
) -> Result<Vec<BindingShape>, Error> {
    shape_for(
        program,
        &r.bindings,
        r.into(),
        limits,
        buffers,
        images,
        no_work,
    )
}
pub(in crate::canvas_wgpu::compute) fn shape_for(
    program: &[BindingLayout],
    actual_bindings: &[ComputeBinding],
    inputs: ShaderResourceInputs<'_>,
    limits: &wgpu::Limits,
    buffers: &[BufferShape],
    images: &super::super::images::ImageShapes,
    no_work: bool,
) -> Result<Vec<BindingShape>, Error> {
    if actual_bindings.len() != program.len() || actual_bindings.len() > MAX_BUFFERS {
        return Err(Error::Invalid("绑定数量与选中entry不同".into()));
    }
    let mut rows = Vec::new();
    let mut views = 0usize;
    for b in actual_bindings {
        let i = program
            .binary_search_by_key(&(b.group, b.binding), |m| (m.group, m.binding))
            .map_err(|_| Error::Invalid("未知或未用entry绑定".into()))?;
        let meta = &program[i];
        let resource = match b.resource {
            ComputeBindingResource::Buffer {
                buffer_slot,
                offset,
                size,
            } => {
                let (space, minimum, stride) = meta
                    .buffer()
                    .ok_or_else(|| Error::Invalid("Buffer不匹配Shader资源类型".into()))?;
                let index = buffers
                    .binary_search_by_key(&buffer_slot, |v| v.slot)
                    .map_err(|_| Error::Invalid("未知buffer slot".into()))?;
                let (kind, align, max) = match space {
                    Space::Uniform => (
                        ComputeBufferKind::Uniform,
                        limits.min_uniform_buffer_offset_alignment,
                        limits.max_uniform_buffer_binding_size,
                    ),
                    Space::Storage { .. } => (
                        ComputeBufferKind::Storage,
                        limits.min_storage_buffer_offset_alignment,
                        limits.max_storage_buffer_binding_size,
                    ),
                };
                if buffers[index].kind != kind
                    || offset
                        .checked_add(size)
                        .is_none_or(|n| n > buffers[index].logical)
                    || size > max
                    || !offset.is_multiple_of(u64::from(align))
                    || (!no_work && (size == 0 || size < minimum))
                    || stride == Some(0)
                {
                    return Err(Error::Invalid(
                        "Buffer类别/范围/最小尺寸/对齐与真实ABI不同".into(),
                    ));
                }
                BoundResource::Buffer {
                    index,
                    offset,
                    size,
                }
            }
            ComputeBindingResource::Texture { texture_slot, view } => {
                let (index, t) = images.texture(texture_slot)?;
                super::super::images::validate_view(&t.descriptor(), view)?;
                let index_view = views;
                views += 1;
                BoundResource::Texture {
                    index,
                    view,
                    view_index: index_view,
                }
            }
            ComputeBindingResource::Sampler { sampler_slot } => {
                let index = images
                    .samplers
                    .iter()
                    .position(|i| inputs.samplers[*i].slot == sampler_slot)
                    .ok_or_else(|| Error::Invalid("未知Sampler slot".into()))?;
                BoundResource::Sampler { index }
            }
        };
        rows.push(BindingShape {
            group: b.group,
            binding: b.binding,
            resource,
        });
    }
    rows.sort_unstable_by_key(|b| (b.group, b.binding));
    if rows
        .windows(2)
        .any(|p| (p[0].group, p[0].binding) == (p[1].group, p[1].binding))
    {
        return Err(Error::Invalid("重复binding".into()));
    }
    // view_index必须随排序重建，不能使用作者输入顺序充当真实view目录。
    let mut next = 0;
    for b in &mut rows {
        if let BoundResource::Texture { view_index, .. } = &mut b.resource {
            *view_index = next;
            next += 1;
        }
    }
    for (i, a) in rows.iter().enumerate() {
        for (j, b) in rows.iter().enumerate().take(i) {
            let write = |k: usize| {
                matches!(
                    program[k].ty,
                    Some(wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        ..
                    }) | Some(wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly
                            | wgpu::StorageTextureAccess::ReadWrite
                            | wgpu::StorageTextureAccess::Atomic,
                        ..
                    })
                )
            };
            if !(write(i) || write(j)) {
                continue;
            }
            let overlap = match (a.resource, b.resource) {
                (
                    BoundResource::Buffer {
                        index: ai,
                        offset: ao,
                        size: az,
                    },
                    BoundResource::Buffer {
                        index: bi,
                        offset: bo,
                        size: bz,
                    },
                ) => ai == bi && ao < bo + bz && bo < ao + az,
                (
                    BoundResource::Texture {
                        index: ai,
                        view: av,
                        ..
                    },
                    BoundResource::Texture {
                        index: bi,
                        view: bv,
                        ..
                    },
                ) => ai == bi && super::super::images::views_overlap(av, bv),
                _ => false,
            };
            if overlap {
                return Err(Error::Invalid(
                    "同物理资源存在交叠可写绑定/Texture subresource".into(),
                ));
            }
        }
    }
    Ok(rows)
}
