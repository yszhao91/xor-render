//! 五槽梯度的288B ABI与不可变GPU owner；精确bits冷去重，不按材质名推断。
pub(super) mod source_mips;
use std::sync::Arc;

use super::bindings::resolve_slots;
use crate::{
    canvas_wgpu::{resource_budget::ResourceLease, scene::textures::TextureCache},
    production::RenderMaterialTextures,
};

/// 288B驻留尺度+五个32B逐槽坐标，混合bits与WGSL uint/f32布局一一对应。
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct MaterialSampling {
    pub(super) scales: [[u32; 4]; 3],
    pub(super) coordinates: [[u32; 8]; 5],
    pub(super) source_mips: [[u32; 4]; 5],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct SamplingKey([u32; 72]);

impl SamplingKey {
    pub(super) fn resolve(
        textures: &RenderMaterialTextures,
        future: Option<crate::canvas_wgpu::scene::materials::TextureQualityView<'_>>,
        current: Option<&TextureCache>,
    ) -> Self {
        let slots = resolve_slots(textures, |name, fallback| {
            if let Some(future) = future {
                name.and_then(|n| future.sampling_metadata.get(n))
                    .map(|metadata| metadata.scale)
                    .unwrap_or([1.0; 2])
            } else {
                current.map_or([1.0; 2], |cache| {
                    cache.binding(name, fallback).sampling_scale
                })
            }
        });
        Self::from_mappings(slots, textures.coordinates.resolved(), false)
            .with_source_mips(resolve_slots(textures, |name, fallback| {
                source_mips::resolve(name, fallback, future, current)
            }))
            .with_texture_reads(textures)
            .with_normal_statistics_flags(if future.is_some() {
                0
            } else {
                current.map_or(0, |cache| {
                    cache.normal_statistics_flags(textures.normal.as_deref())
                })
            })
    }
    /// 在绑定期决定基础材质读取。word11 的高字节同时适用于 uint 和旧 vec4<f32>
    /// 布局，非零位型都是普通有限浮点，避免后端将次正规数冲零。此字参与冷计划和 COW。
    fn with_texture_reads(mut self, t: &RenderMaterialTextures) -> Self {
        let samplers = t.samplers.resolved();
        // 这两个槽均绑定线性白色缺省值。已声明、仍在流送的图必须保留真实读取。
        let mr = t.metallic_roughness.is_some();
        let shared = mr
            && t.metallic_roughness == t.occlusion
            && samplers[2] == samplers[3]
            && self.0[4..6] == self.0[6..8]
            && self.0[28..36] == self.0[36..44]
            && self.0[60..64] == self.0[64..68];
        let reads = u32::from(mr)
            | (u32::from(t.occlusion.is_some()) << 1)
            | (u32::from(shared) << 2)
            | (u32::from(t.emissive.is_some()) << 3);
        self.0[11] = reads << 24;
        self
    }
    /// 288B word10是uint统计合同；半球位互斥，available只来自真实pair。
    pub(super) fn with_normal_statistics_flags(mut self, flags: u32) -> Self {
        assert!(flags & !15 == 0 && flags & 6 != 6 && (flags == 0 || flags & 1 != 0));
        self.0[10] = flags;
        self
    }
    pub(super) fn with_derivative_normal(mut self, value: bool) -> Self {
        self.0[27] |= u32::from(value);
        self
    }
    #[cfg(test)]
    pub(super) fn from_slots(slots: [[f32; 2]; 5]) -> Self {
        Self::from_mappings(slots, [xor_asset::TextureUvTransform::default(); 5], false)
    }
    fn from_mappings(
        slots: [[f32; 2]; 5],
        coordinates: [xor_asset::TextureUvTransform; 5],
        derivative: bool,
    ) -> Self {
        assert!(slots.iter().flatten().all(|v| v.is_finite() && *v > 0.0));
        let mut words = [0; 72];
        for (i, scale) in slots.into_iter().enumerate() {
            words[2 * i] = scale[0].to_bits();
            words[2 * i + 1] = scale[1].to_bits();
        }
        for (i, uv) in coordinates.into_iter().enumerate() {
            let (s, c) = uv.rotation.sin_cos();
            let linear = [
                c * uv.scale[0],
                -s * uv.scale[1],
                s * uv.scale[0],
                c * uv.scale[1],
            ];
            // 默认的+0矩阵规范化保留旧采样位置；符号0不改变作者物理语义。
            let f = |v: f32| if v == 0.0 { 0 } else { v.to_bits() };
            let first = 12 + i * 8;
            words[first..first + 8].copy_from_slice(&[
                f(linear[0]),
                f(linear[1]),
                uv.offset[0].to_bits(),
                uv.tex_coord,
                f(linear[2]),
                f(linear[3]),
                uv.offset[1].to_bits(),
                u32::from(i == 1 && (derivative || linear != [1.0, 0.0, 0.0, 1.0])),
            ]);
        }
        for i in 0..5 {
            words[52 + i * 4..56 + i * 4].copy_from_slice(&[1, 1, 1, 0]);
        }
        Self(words)
    }
    fn with_source_mips(mut self, values: [[u32; 4]; 5]) -> Self {
        for (i, v) in values.into_iter().enumerate() {
            self.0[52 + i * 4..56 + i * 4].copy_from_slice(&v);
        }
        self
    }
    pub(super) fn signature(self) -> [u32; 72] {
        self.0
    }
    pub(super) fn parameters(self) -> MaterialSampling {
        MaterialSampling {
            source_mips: std::array::from_fn(|i| {
                self.0[52 + i * 4..56 + i * 4].try_into().unwrap()
            }),
            scales: std::array::from_fn(|i| self.0[i * 4..i * 4 + 4].try_into().unwrap()),
            coordinates: std::array::from_fn(|i| {
                self.0[12 + i * 8..20 + i * 8].try_into().unwrap()
            }),
        }
    }
}

/// 实际Buffer与该次288B收费不可分离；BG/冷计划/旧帧共享这一个owner。
pub(super) struct SamplingOwner {
    pub(super) buffer: wgpu::Buffer,
    pub(super) lease: ResourceLease,
    pub(super) key: SamplingKey,
}

impl SamplingOwner {
    pub(super) fn create(
        device: &wgpu::Device,
        key: SamplingKey,
        lease: ResourceLease,
    ) -> Arc<Self> {
        assert_eq!(lease.bytes(), 288);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor 五槽材质采样参数288B"),
            size: 288,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        buffer
            .slice(..)
            .get_mapped_range_mut()
            .copy_from_slice(bytemuck::bytes_of(&key.parameters()));
        buffer.unmap();
        Arc::new(Self { buffer, lease, key })
    }
}

#[cfg(test)]
mod tests;
