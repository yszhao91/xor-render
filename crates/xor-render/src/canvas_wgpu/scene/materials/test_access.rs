//! 专项观察实际 GPU 句柄时同时持有容量凭证，避免测试提前释放收费。

use super::MaterialGpuCache;
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::textures::TextureFallback};

impl MaterialGpuCache {
    /// 实际named bank句柄与同allocation票据配对；观察者不能提前退款。
    pub(in crate::canvas_wgpu::scene) fn test_named_bank_owner(
        &self,
    ) -> Option<(wgpu::Buffer, ResourceLease)> {
        self.named
            .as_ref()
            .map(|o| (o.buffer.clone(), o.lease.clone()))
    }

    /// 观察实际五个Sampler句柄；wGPU旧BG也强持同句柄，不另造编号。
    pub(in crate::canvas_wgpu::scene) fn test_material_samplers(
        &self,
        key: &super::MaterialBindingKey,
    ) -> [wgpu::Sampler; 5] {
        key.samplers
            .map(|d| self.textures.material_sampler(d).clone())
    }

    /// 属性降级的实际Uniform与分配凭证配对；观察者也必须保持最后owner收费。
    pub(in crate::canvas_wgpu::scene) fn test_uniform_owners(
        &self,
    ) -> Vec<(wgpu::Buffer, ResourceLease)> {
        self.materials
            .values()
            .filter_map(|material| {
                material
                    ._uniform
                    .as_ref()
                    .map(|buffer| (buffer.clone(), material.parameter_lease.clone()))
            })
            .collect()
    }

    /// 裸绑定观察者同时持有参数和纹理依赖，不提前归还旧绑定容量。
    pub(in crate::canvas_wgpu::scene) fn test_binding_leases(&self) -> Vec<ResourceLease> {
        self.materials
            .values()
            .flat_map(|material| {
                std::iter::once(material.parameter_lease.clone())
                    .chain(std::iter::once(material.sampling.lease.clone()))
                    .chain(std::iter::once(material.named.lease.clone()))
                    .chain(material.coating.iter().map(|c| c.lease.clone()))
                    .chain(material.specular.iter().map(|s| s.lease.clone()))
                    .chain(material.texture_leases.iter().cloned())
            })
            .collect()
    }

    /// 裸旧BG观察同时配全部参数/采样/纹理票据；不能只clone BG提前退款。
    pub(in crate::canvas_wgpu::scene) fn test_bindings_with_resources(
        &self,
    ) -> Vec<(wgpu::BindGroup, Vec<ResourceLease>)> {
        self.materials
            .values()
            .map(|material| {
                (
                    material.bind_group.clone(),
                    std::iter::once(material.parameter_lease.clone())
                        .chain(std::iter::once(material.sampling.lease.clone()))
                        .chain(material.coating.iter().map(|c| c.lease.clone()))
                        .chain(material.specular.iter().map(|s| s.lease.clone()))
                        .chain(material.texture_leases.iter().cloned())
                        .collect(),
                )
            })
            .collect()
    }

    /// 真实采样Buffer/凭证成对观察，按allocation而非材质键去重。
    pub(in crate::canvas_wgpu::scene) fn test_sampling_owners(
        &self,
    ) -> Vec<(wgpu::Buffer, ResourceLease)> {
        let mut owners: Vec<(wgpu::Buffer, ResourceLease)> = Vec::new();
        for material in self.materials.values() {
            if !owners
                .iter()
                .any(|(_, lease)| lease.same_allocation(&material.sampling.lease))
            {
                owners.push((
                    material.sampling.buffer.clone(),
                    material.sampling.lease.clone(),
                ));
            }
        }
        owners
    }

    /// 观察真正主图涂层BG及128B owner；持有配对票据，不造测试资源身份。
    pub(in crate::canvas_wgpu::scene) fn test_coating_owners(
        &self,
    ) -> Vec<(wgpu::Buffer, ResourceLease)> {
        let mut owners = Vec::new();
        for material in self.materials.values() {
            if let Some(c) = &material.coating {
                if !owners
                    .iter()
                    .any(|(_, lease): &(_, ResourceLease)| lease.same_allocation(&c.lease))
                {
                    owners.push((c.buffer.clone(), c.lease.clone()));
                }
            }
        }
        owners
    }
    pub(in crate::canvas_wgpu::scene) fn test_coated_bindings_with_resources(
        &self,
    ) -> Vec<(wgpu::BindGroup, Vec<ResourceLease>)> {
        self.materials
            .values()
            .filter_map(|m| {
                m.coated_bind_group.as_ref().map(|bg| {
                    (
                        bg.clone(),
                        std::iter::once(m.parameter_lease.clone())
                            .chain(std::iter::once(m.sampling.lease.clone()))
                            .chain(std::iter::once(m.named.lease.clone()))
                            .chain(m.coating.iter().map(|c| c.lease.clone()))
                            .chain(m.specular.iter().map(|s| s.lease.clone()))
                            .chain(m.texture_leases.iter().cloned())
                            .collect(),
                    )
                })
            })
            .collect()
    }
    /// 兼容既有同步图像探针；裸句柄仅用于观察，不能证明资源收费寿命。
    pub(in crate::canvas_wgpu::scene) fn test_asset_texture(&self, key: &str) -> wgpu::Texture {
        self.test_asset_texture_with_resource(key).0
    }

    /// 实际命名槽的句柄与收费票据必须同时归还；缺失时仍使用 checker。
    pub(in crate::canvas_wgpu::scene) fn test_asset_texture_with_resource(
        &self,
        key: &str,
    ) -> (wgpu::Texture, ResourceLease) {
        let binding = self.textures.binding(Some(key), TextureFallback::WhiteSrgb);
        (binding.view.texture().clone(), binding.lease.clone())
    }

    /// 顺序固定为 WhiteSrgb、WhiteLinear、FlatNormal、Missing，含未被材质使用的 bank。
    pub(in crate::canvas_wgpu::scene) fn test_fallbacks(
        &self,
    ) -> [(wgpu::Texture, ResourceLease); 4] {
        self.textures.test_fallbacks()
    }
}

impl MaterialGpuCache {
    /// 实际统计Texture/原票据成对观察；不能裸clone导致提前退款。
    pub(in crate::canvas_wgpu::scene) fn test_normal_moment_planes(
        &self,
        key: Option<&str>,
    ) -> Option<[(wgpu::Texture, ResourceLease); 2]> {
        self.textures.test_normal_moment_planes(key)
    }
}

impl MaterialGpuCache {
    /// 两槽实际128B owner与收费票据成对观察，不以BG/rawbuffer猜寿命。
    pub(in crate::canvas_wgpu::scene) fn test_specular_owners(
        &self,
    ) -> Vec<(wgpu::Buffer, ResourceLease)> {
        let mut owners = Vec::new();
        for material in self.materials.values() {
            if let Some(s) = &material.specular {
                if !owners
                    .iter()
                    .any(|(_, lease): &(_, ResourceLease)| lease.same_allocation(&s.lease))
                {
                    owners.push((s.buffer.clone(), s.lease.clone()));
                }
            }
        }
        owners
    }
    pub(in crate::canvas_wgpu::scene) fn test_specular_bindings_with_resources(
        &self,
    ) -> Vec<(wgpu::BindGroup, Vec<ResourceLease>)> {
        self.materials
            .values()
            .filter_map(|m| {
                m.specular_bind_group.as_ref().map(|bg| {
                    (
                        bg.clone(),
                        std::iter::once(m.parameter_lease.clone())
                            .chain(std::iter::once(m.sampling.lease.clone()))
                            .chain(m.coating.iter().map(|c| c.lease.clone()))
                            .chain(m.specular.iter().map(|s| s.lease.clone()))
                            .chain(m.texture_leases.iter().cloned())
                            .collect(),
                    )
                })
            })
            .collect()
    }
}
