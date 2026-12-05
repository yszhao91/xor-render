//! 绑定和容量依赖来自同一次槽解析；每个实际纹理分配仅保留一个别名。

use super::sampling::SamplingOwner;
use std::{num::NonZeroU64, sync::Arc};

use super::{MaterialBindingKey, MaterialGpuCache};
use crate::canvas_wgpu::scene::textures::{TextureCache, TextureFallback};
use crate::{
    canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads},
    production::RenderMaterialTextures,
};

pub(super) struct GpuMaterial {
    pub(super) named_descriptor: [u32; 4],
    pub(super) named: std::sync::Arc<super::named::BankOwner>,
    pub(super) control: Option<Arc<super::super::terrain::control::ControlTextureOwner>>,
    pub(super) control_bind_group: Option<wgpu::BindGroup>,
    pub(super) normal: Option<Arc<super::super::terrain::surface_normals::NormalBindingOwner>>,
    pub(super) _uniform: Option<wgpu::Buffer>,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) texture_leases: Vec<ResourceLease>,
    pub(super) parameter_lease: ResourceLease,
    pub(super) sampling: Arc<SamplingOwner>,
    pub(super) coating: Option<Arc<super::coating::CoatSamplingOwner>>,
    pub(super) coated_bind_group: Option<wgpu::BindGroup>,
    pub(super) specular: Option<Arc<super::specular::SpecSamplingOwner>>,
    pub(super) specular_bind_group: Option<wgpu::BindGroup>,
    pub(super) glass: Option<Arc<super::glass::GlassSamplingOwner>>,
    pub(super) glass_bind_group: Option<wgpu::BindGroup>,
    pub(super) layers: Option<Arc<super::surface_layers::LayerSamplingOwner>>,
    pub(super) layers_bind_group: Option<wgpu::BindGroup>,
    pub(super) layers_opaque_bind_group: Option<wgpu::BindGroup>,
    pub(super) lightmap_bind_group: Option<wgpu::BindGroup>,
    pub(super) lightmap_opaque_bind_group: Option<wgpu::BindGroup>,
}

impl MaterialGpuCache {
    /// 实际绑定携带当前帧只读票据；重放上传不能继承旧材质读者。
    /// 返回值只借用缓存，不延长 uploads 的可变借用。
    pub(in crate::canvas_wgpu::scene) fn bind_group_with_resources<'a>(
        &'a self,
        key: &MaterialBindingKey,
        uploads: &mut FrameUploads<'_>,
    ) -> &'a wgpu::BindGroup {
        let material = self
            .materials
            .get(key)
            .expect("场景更新必须预先创建材质绑定");
        // 没有参数上传的稳定帧也是实际Shader读者，不应随旧Copy日志一同重放。
        uploads.retain_frame_resource(material.parameter_lease.clone());
        uploads.retain_frame_resource(material.named.lease.clone());
        uploads.retain_frame_resource(material.sampling.lease.clone());
        if let Some(normal) = &material.normal {
            normal.retain(uploads);
        }
        for lease in &material.texture_leases {
            uploads.retain_frame_resource(lease.clone());
        }
        &material.bind_group
    }

    /// 主表面读独立涂层族；共享表面/阴影仍调用基础绑定入口。
    pub(in crate::canvas_wgpu::scene) fn main_bind_group_with_resources<'a>(
        &'a self,
        key: &MaterialBindingKey,
        uploads: &mut FrameUploads<'_>,
    ) -> &'a wgpu::BindGroup {
        self.bind_group_with_resources(key, uploads);
        let material = self.materials.get(key).unwrap();
        if let Some(coating) = &material.coating {
            uploads.retain_frame_resource(coating.lease.clone());
        }
        if let Some(specular) = &material.specular {
            uploads.retain_frame_resource(specular.lease.clone());
        }
        material
            .specular_bind_group
            .as_ref()
            .or(material.coated_bind_group.as_ref())
            .unwrap_or(&material.bind_group)
    }
    /// 旧图像探针同步持有 renderer；此入口不提供纹理寿命验证。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn bind_group(
        &self,
        key: &MaterialBindingKey,
    ) -> &wgpu::BindGroup {
        &self
            .materials
            .get(key)
            .expect("场景更新必须预先创建材质绑定")
            .bind_group
    }
}

mod creation;
pub(super) use creation::create_binding_with_normal;

/// 基础与涂层族共用同一个参数表和五槽owner；不复制参数费用。
pub(super) fn binding_entries<'a>(
    buffers: super::named::Buffers<'a>,
    cache: &'a TextureCache,
    textures: &RenderMaterialTextures,
    storage: bool,
) -> (Vec<wgpu::BindGroupEntry<'a>>, Vec<ResourceLease>) {
    let (buffer, sampling, named, descriptor) = buffers;
    let slots = resolve_slots(textures, |key, fallback| cache.binding(key, fallback));
    // 坐标来自同一冷材质；几何frame模式已由当前batch计划准入，纹理尺度重新对实际view核对。
    let expected = super::sampling::SamplingKey::resolve(textures, None, Some(cache))
        .with_derivative_normal(sampling.key.signature()[27] != 0);
    assert_eq!(
        sampling.key, expected,
        "288B必须来自当前实际绑定的同一五槽目录"
    );
    let statistics = cache.normal_statistics_binding(textures.normal.as_deref());
    let mut texture_leases = unique_leases(
        slots
            .iter()
            .map(|slot| slot.lease)
            .chain(statistics.as_ref().into_iter().flat_map(|pair| pair.leases)),
    );
    assert_eq!(
        sampling.key.signature()[10],
        statistics.as_ref().map_or(0, |pair| pair.flags)
    );
    debug_assert_eq!(sampling.buffer.size(), sampling.lease.bytes());
    let descriptors = textures.samplers.resolved();
    let mut entries = vec![
        wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: if storage {
                    None
                } else {
                    NonZeroU64::new(
                        crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
                    )
                },
            }),
        },
        texture_entry(1, slots[0].view),
        texture_entry(2, slots[1].view),
        texture_entry(3, slots[2].view),
        texture_entry(4, slots[3].view),
        texture_entry(5, slots[4].view),
        wgpu::BindGroupEntry {
            binding: 6,
            resource: wgpu::BindingResource::Sampler(cache.material_sampler(descriptors[0])),
        },
        wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &sampling.buffer,
                offset: 0,
                size: NonZeroU64::new(288),
            }),
        },
    ];
    entries.push(named.entry(descriptor));
    entries.extend(
        descriptors[1..]
            .iter()
            .enumerate()
            .map(|(i, &d)| wgpu::BindGroupEntry {
                binding: 8 + i as u32,
                resource: wgpu::BindingResource::Sampler(cache.material_sampler(d)),
            }),
    );
    if let Some(pair) = statistics {
        entries.extend(
            pair.views
                .into_iter()
                .enumerate()
                .map(|(plane, view)| texture_entry(12 + plane as u32, view)),
        );
    }
    let fallback = cache.binding(None, TextureFallback::FlatNormal);
    if !texture_leases
        .iter()
        .any(|lease| lease.same_allocation(fallback.lease))
    {
        texture_leases.push(fallback.lease.clone());
    }
    entries.extend(super::super::terrain::surface_normals::entries(
        None,
        fallback.view,
        &sampling.buffer,
    ));
    (entries, texture_leases)
}

/// 五槽顺序与既有 Shader ABI 一致；命名缺失的 checker 语义由缓存解析。
pub(super) fn resolve_slots<T>(
    textures: &RenderMaterialTextures,
    mut resolve: impl FnMut(Option<&str>, TextureFallback) -> T,
) -> [T; 5] {
    [
        resolve(textures.base_color.as_deref(), TextureFallback::WhiteSrgb),
        resolve(textures.normal.as_deref(), TextureFallback::FlatNormal),
        resolve(
            textures.metallic_roughness.as_deref(),
            TextureFallback::WhiteLinear,
        ),
        resolve(textures.occlusion.as_deref(), TextureFallback::WhiteLinear),
        resolve(textures.emissive.as_deref(), TextureFallback::WhiteSrgb),
    ]
}

/// 只去重同一次实际分配；资产名、CPU 载荷和跨预算域数值 id 都不是身份。
pub(super) fn unique_leases<'a>(
    leases: impl Iterator<Item = &'a ResourceLease>,
) -> Vec<ResourceLease> {
    let mut unique: Vec<ResourceLease> = Vec::with_capacity(7);
    for lease in leases {
        if !unique.iter().any(|old| old.same_allocation(lease)) {
            unique.push(lease.clone());
        }
    }
    unique
}

pub(super) fn texture_entry(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

#[cfg(test)]
#[path = "bindings/tests.rs"]
mod tests;
