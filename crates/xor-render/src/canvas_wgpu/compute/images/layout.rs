use super::{
    super::{
        layout::{BindingLayout, SamplingPairs},
        types::*,
        ComputeError as E,
    },
    sampler,
    shape::ImageShapes,
    view,
};
use xor_xsl::shader_module::{
    ShaderModuleResourceKind as K, ShaderScalarKind as S, ShaderTextureClass as C,
    ShaderTextureDimension as D,
};
pub(in crate::canvas_wgpu::compute) fn binding_type<'a>(
    kind: &K,
    actual: &ComputeBindingResource,
    shapes: &ImageShapes,
    r: impl Into<ShaderResourceInputs<'a>>,
) -> Result<wgpu::BindingType, E> {
    let r: ShaderResourceInputs<'a> = r.into();
    match (kind, actual) {
        (K::Sampler { comparison: false }, ComputeBindingResource::Sampler { sampler_slot }) => {
            let s = r
                .samplers
                .iter()
                .find(|s| s.slot == *sampler_slot)
                .ok_or_else(|| E::Invalid("未知Sampler slot".into()))?;
            Ok(wgpu::BindingType::Sampler(if sampler::filtering(s) {
                wgpu::SamplerBindingType::Filtering
            } else {
                wgpu::SamplerBindingType::NonFiltering
            }))
        }
        (
            K::Texture { .. },
            ComputeBindingResource::Texture {
                texture_slot,
                view: v,
            },
        ) => {
            let (_, t) = shapes.texture(*texture_slot)?;
            texture_binding_type(kind, &t.descriptor(), *v)
        }

        _ => Err(E::Unsupported(
            "资源类别不匹配或比较Sampler尚未接Depth".into(),
        )),
    }
}
/// 上传图像和真实Scene附件共用的维数/格式/usage/BGL核。
pub(in crate::canvas_wgpu) fn texture_binding_type(
    kind: &K,
    t: &super::TextureDescriptor,
    v: ComputeTextureView,
) -> Result<wgpu::BindingType, E> {
    let K::Texture {
        dimension,
        arrayed,
        class,
    } = kind
    else {
        return Err(E::Invalid("Texture绑定要求真实Texture声明".into()));
    };
    view::validate(t, v)?;
    let expected = match (dimension, arrayed) {
        (D::D2, false) => ComputeTextureViewDimension::D2,
        (D::D2, true) => ComputeTextureViewDimension::D2Array,
        (D::D3, false) => ComputeTextureViewDimension::D3,
        (D::Cube, false) => ComputeTextureViewDimension::Cube,
        (D::Cube, true) => ComputeTextureViewDimension::CubeArray,
        _ => return Err(E::Unsupported("本片不接D1/非法array维数".into())),
    };
    if v.dimension != expected {
        return Err(E::Invalid("Shader纹理维数与真实view不同".into()));
    }
    let vd = view::view_dimension(v.dimension);
    match class {
        C::Sampled {
            kind,
            multisampled: false,
        } => {
            if !t.usage.contains(wgpu::TextureUsages::TEXTURE_BINDING)
                || !t
                    .features
                    .allowed_usages
                    .contains(wgpu::TextureUsages::TEXTURE_BINDING)
            {
                return Err(E::Unsupported("实际格式不可采样绑定".into()));
            }
            let mut sample_type = t
                .format
                .gpu()
                .sample_type(None, None)
                .ok_or_else(|| E::Unsupported("格式无Color sample type".into()))?;
            if matches!(sample_type, wgpu::TextureSampleType::Float { .. }) {
                sample_type = wgpu::TextureSampleType::Float {
                    filterable: t
                        .features
                        .flags
                        .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
                }
            }
            let matched = matches!(
                (kind, sample_type),
                (S::Float, wgpu::TextureSampleType::Float { .. })
                    | (S::Sint, wgpu::TextureSampleType::Sint)
                    | (S::Uint, wgpu::TextureSampleType::Uint)
            );
            if !matched {
                return Err(E::Invalid("Shader sampled标量类型与真实格式不同".into()));
            }
            Ok(wgpu::BindingType::Texture {
                sample_type,
                view_dimension: vd,
                multisampled: false,
            })
        }
        C::Storage {
            naga29_format,
            read,
            write,
            atomic: false,
        } => {
            if t.format.storage_name() != Some(naga29_format.as_str())
                || v.mip_count != 1
                || !t.usage.contains(wgpu::TextureUsages::STORAGE_BINDING)
                || !t
                    .features
                    .allowed_usages
                    .contains(wgpu::TextureUsages::STORAGE_BINDING)
            {
                return Err(E::Unsupported(
                    "StorageImage真实格式/单mip/usage不满足声明".into(),
                ));
            }
            let (access, flag) = match (read, write) {
                (true, true) => (
                    wgpu::StorageTextureAccess::ReadWrite,
                    wgpu::TextureFormatFeatureFlags::STORAGE_READ_WRITE,
                ),
                (true, false) => (
                    wgpu::StorageTextureAccess::ReadOnly,
                    wgpu::TextureFormatFeatureFlags::STORAGE_READ_ONLY,
                ),
                (false, true) => (
                    wgpu::StorageTextureAccess::WriteOnly,
                    wgpu::TextureFormatFeatureFlags::STORAGE_WRITE_ONLY,
                ),
                _ => return Err(E::Invalid("StorageImage无读写权限".into())),
            };
            if !t.features.flags.contains(flag) {
                return Err(E::Unsupported(
                    "实际Device不支持StorageImage声明访问模式".into(),
                ));
            }
            Ok(wgpu::BindingType::StorageTexture {
                access,
                format: t.format.gpu(),
                view_dimension: vd,
            })
        }
        _ => Err(E::Unsupported(
            "本片未接Depth/MSAA/External/Storage atomics".into(),
        )),
    }
}
pub(in crate::canvas_wgpu::compute) fn validate_pairs(
    bindings: &[BindingLayout],
    pairs: &SamplingPairs,
) -> Result<(), E> {
    for (t, s) in pairs {
        let find = |key: &[u32; 2]| {
            bindings
                .iter()
                .find(|b| b.group == key[0] && b.binding == key[1])
                .and_then(|b| b.ty)
                .ok_or_else(|| E::Invalid("共同核采样对没有实际binding".into()))
        };
        if matches!(
            (find(t)?, find(s)?),
            (
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false }
                        | wgpu::TextureSampleType::Sint
                        | wgpu::TextureSampleType::Uint,
                    ..
                },
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
            )
        ) {
            return Err(E::Unsupported(
                "实际采样对纹理不可过滤（Float32或整数），禁止悄改格式/filter".into(),
            ));
        }
    }
    Ok(())
}
