//! 所有作者阶段共用同一资源反射/限额核，visibility只由真实entry阶段给出。
use super::*;
pub(in crate::canvas_wgpu::compute) fn bindings(
    reflection: &ShaderModuleReflection,
    limits: &wgpu::Limits,
) -> Result<Vec<BindingLayout>, E> {
    let [entry] = reflection.entries.as_slice() else {
        return Err(E::Invalid("特化结果不是唯一entry".into()));
    };
    let visibility = match entry.stage {
        ShaderModuleStage::Compute => wgpu::ShaderStages::COMPUTE,
        ShaderModuleStage::Vertex => wgpu::ShaderStages::VERTEX,
        ShaderModuleStage::Fragment => wgpu::ShaderStages::FRAGMENT,
        _ => return Err(E::Unsupported("当前作者Host未接该stage".into())),
    };
    let mut result = Vec::new();
    let (mut uniforms, mut storage, mut textures, mut images, mut samplers) = (0, 0, 0, 0, 0);
    result
        .try_reserve_exact(entry.resources.len())
        .map_err(|_| E::Invalid("entry资源目录分配失败".into()))?;
    for usage in &entry.resources {
        let resource = &reflection.resources[usage.resource_index];
        if resource.group >= limits.max_bind_groups
            || resource.binding >= limits.max_bindings_per_bind_group
        {
            return Err(E::Invalid("group/binding超过设备限额".into()));
        }
        let ty = match &resource.kind {
            Kind::Buffer {
                address_space,
                layout,
            } => {
                let min = layout
                    .minimum_size
                    .ok_or_else(|| E::Invalid("buffer布局仍需特化".into()))?;
                Some(wgpu::BindingType::Buffer {
                    ty: match address_space {
                        Space::Uniform => {
                            uniforms += 1;
                            wgpu::BufferBindingType::Uniform
                        }
                        Space::Storage { write, .. } => {
                            storage += 1;
                            wgpu::BufferBindingType::Storage { read_only: !*write }
                        }
                    },
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(min),
                })
            }
            Kind::Texture { class, .. } => {
                if matches!(
                    class,
                    xor_xsl::shader_module::ShaderTextureClass::Storage { .. }
                ) {
                    images += 1
                } else {
                    textures += 1
                };
                None
            }
            Kind::Sampler { .. } => {
                samplers += 1;
                None
            }
            _ => return Err(E::Unsupported("本片不支持binding array/加速结构".into())),
        };
        result.push(BindingLayout {
            group: resource.group,
            binding: resource.binding,
            kind: resource.kind.clone(),
            ty,
            visibility,
        });
    }
    if result.len() > MAX_BUFFERS
        || uniforms > limits.max_uniform_buffers_per_shader_stage
        || storage > limits.max_storage_buffers_per_shader_stage
        || textures > limits.max_sampled_textures_per_shader_stage
        || images > limits.max_storage_textures_per_shader_stage
        || samplers > limits.max_samplers_per_shader_stage
    {
        return Err(E::Invalid("entry真实资源数量超过设备限额".into()));
    }
    result.sort_unstable_by_key(|b| (b.group, b.binding));
    if result
        .windows(2)
        .any(|p| (p[0].group, p[0].binding) == (p[1].group, p[1].binding))
    {
        return Err(E::Invalid("entry重复binding".into()));
    }
    Ok(result)
}
