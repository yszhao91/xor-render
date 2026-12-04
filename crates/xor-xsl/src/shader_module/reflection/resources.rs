//! 按已验证类型反射声明权限；实际entry使用在entries中独立读取。
use super::*;
use naga::{AddressSpace, ArraySize, Handle, Type, TypeInner};

pub(super) struct Resources {
    pub values: Vec<ShaderModuleResource>,
    pub handles: Vec<Handle<naga::GlobalVariable>>,
}

pub(super) fn reflect(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
) -> Result<Resources, String> {
    let mut values = Vec::new();
    let mut handles = Vec::new();
    for (handle, global) in module.global_variables.iter() {
        let Some(binding) = &global.binding else {
            continue;
        };
        values.push(ShaderModuleResource {
            name: global.name.clone(),
            group: binding.group,
            binding: binding.binding,
            kind: kind(module, info, global.ty, global.space)?,
        });
        handles.push(handle);
    }
    Ok(Resources { values, handles })
}

fn kind(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    ty: Handle<Type>,
    space: AddressSpace,
) -> Result<ShaderModuleResourceKind, String> {
    if let TypeInner::BindingArray { base, size } = module.types[ty].inner {
        return Ok(ShaderModuleResourceKind::BindingArray {
            element: Box::new(kind(module, info, base, space)?),
            size: match size {
                ArraySize::Constant(n) => ShaderBindingArraySize::Constant(n.get()),
                ArraySize::Dynamic => ShaderBindingArraySize::Runtime,
                ArraySize::Pending(value) => ShaderBindingArraySize::Override {
                    override_index: value.index(),
                },
            },
        });
    }
    let address_space = match space {
        AddressSpace::Uniform => Some(ShaderBufferAddressSpace::Uniform),
        AddressSpace::Storage { access } => Some(ShaderBufferAddressSpace::Storage {
            read: access.contains(naga::StorageAccess::LOAD),
            write: access.contains(naga::StorageAccess::STORE),
        }),
        _ => None,
    };
    if let Some(address_space) = address_space {
        return Ok(ShaderModuleResourceKind::Buffer {
            address_space,
            layout: ShaderBufferLayout {
                minimum_size: info[ty]
                    .contains(naga::valid::TypeFlags::CREATION_RESOLVED)
                    .then(|| {
                        module.types[ty]
                            .inner
                            .try_size(module.to_ctx())
                            .map(u64::from)
                    })
                    .flatten(),
                runtime_array_stride: runtime_stride(module, ty),
            },
        });
    }
    Ok(match module.types[ty].inner {
        TypeInner::Image {
            dim,
            arrayed,
            class,
        } => ShaderModuleResourceKind::Texture {
            dimension: match dim {
                naga::ImageDimension::D1 => ShaderTextureDimension::D1,
                naga::ImageDimension::D2 => ShaderTextureDimension::D2,
                naga::ImageDimension::D3 => ShaderTextureDimension::D3,
                naga::ImageDimension::Cube => ShaderTextureDimension::Cube,
            },
            arrayed,
            class: match class {
                naga::ImageClass::Sampled { kind, multi } => ShaderTextureClass::Sampled {
                    kind: scalar_kind(kind),
                    multisampled: multi,
                },
                naga::ImageClass::Depth { multi } => ShaderTextureClass::Depth {
                    multisampled: multi,
                },
                naga::ImageClass::External => ShaderTextureClass::External,
                naga::ImageClass::Storage { format, access } => ShaderTextureClass::Storage {
                    naga29_format: format!("{format:?}"),
                    read: access.contains(naga::StorageAccess::LOAD),
                    write: access.contains(naga::StorageAccess::STORE),
                    atomic: access.contains(naga::StorageAccess::ATOMIC),
                },
            },
        },
        TypeInner::Sampler { comparison } => ShaderModuleResourceKind::Sampler { comparison },
        TypeInner::AccelerationStructure { vertex_return } => {
            ShaderModuleResourceKind::AccelerationStructure { vertex_return }
        }
        _ => return Err("已验证binding包含尚不能精确反射的资源类型".into()),
    })
}

fn runtime_stride(module: &naga::Module, mut ty: Handle<Type>) -> Option<u32> {
    loop {
        match &module.types[ty].inner {
            TypeInner::Array {
                size: ArraySize::Dynamic,
                stride,
                ..
            } => return Some(*stride),
            TypeInner::Struct { members, .. } => ty = members.last()?.ty,
            _ => return None,
        }
    }
}
