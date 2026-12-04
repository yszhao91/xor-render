//! 一次Target reserve产出真实三票据；GPU创建只消费票据，不二次额度准入。
use super::{owner::LocalShadowOwner, types::*};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
};
use std::{num::NonZeroU64, sync::Arc};
pub(super) struct AdmittedLocalShadowTargets {
    pub(super) sizes: [u64; 3],
    pub(super) strides: [u64; 2],
    pub(super) resolution: u32,
    pub(super) face_count: u32,
    pub(super) leases: [ResourceLease; 3],
}
impl AdmittedLocalShadowTargets {
    pub(super) fn new(
        limits: &wgpu::Limits,
        budget: &ResourceBudget,
        resolution: u32,
        faces: u32,
    ) -> Result<Self, CanvasRenderError> {
        let fail = || CanvasRenderError::InvalidSceneLight {
            reason: "局部阴影descriptor/容量算术无效",
        };
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        if alignment == 0 || !alignment.is_power_of_two() || !(1..=48).contains(&faces) {
            return Err(fail());
        }
        let strides = [LOOKUP_BYTES, RASTER_BYTES].map(|n| n.div_ceil(alignment) * alignment);
        let sizes = [
            u64::from(resolution)
                .checked_mul(u64::from(resolution))
                .and_then(|n| n.checked_mul(4))
                .and_then(|n| n.checked_mul(u64::from(faces)))
                .ok_or_else(fail)?,
            strides[0].checked_mul(16).ok_or_else(fail)?,
            strides[1].checked_mul(u64::from(faces)).ok_or_else(fail)?,
        ];
        if resolution > limits.max_texture_dimension_2d
            || faces > limits.max_texture_array_layers
            || LOOKUP_BYTES > limits.max_uniform_buffer_binding_size
            || sizes[1..]
                .iter()
                .any(|n| *n > limits.max_buffer_size || *n > u64::from(u32::MAX))
        {
            return Err(fail());
        }
        let total = sizes
            .iter()
            .try_fold(0u64, |sum, b| sum.checked_add(*b))
            .ok_or_else(fail)?;
        let mut reservation = budget.reserve(total).map_err(|error| match error {
            ResourceBudgetError::Capacity {
                required_bytes,
                limit_bytes,
            } => CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "局部阴影array/lookup/raster全部活owner",
                requested_bytes: total,
                reserved_bytes: required_bytes - total,
                max_bytes: limit_bytes,
            },
            _ => fail(),
        })?;
        let leases = sizes.map(|n| reservation.lease(n).expect("获准三实际资源"));
        Ok(Self {
            sizes,
            strides,
            resolution,
            face_count: faces,
            leases,
        })
    }
    pub(super) fn create(
        self,
        device: &wgpu::Device,
        program: &super::program::LocalShadowProgram,
    ) -> Arc<LocalShadowOwner> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Xor Point/Spot owned standard depth array"),
            size: wgpu::Extent3d {
                width: self.resolution,
                height: self.resolution,
                depth_or_array_layers: self.face_count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | if cfg!(test) {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let layers = (0..self.face_count)
            .map(|face| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: face,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let lookup = buffer("Xor local shadow 3344B lookup slab", self.sizes[1]);
        let raster = buffer("Xor local shadow 80B raster slab", self.sizes[2]);
        let raster_binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor local shadow private paired matrix binding"),
            layout: &program.raster_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &raster,
                    offset: 0,
                    size: NonZeroU64::new(RASTER_BYTES),
                }),
            }],
        });
        Arc::new(LocalShadowOwner {
            texture,
            view,
            layers,
            lookup,
            raster,
            raster_binding,
            lookup_stride: self.strides[0],
            raster_stride: self.strides[1],
            resolution: self.resolution,
            face_count: self.face_count,
            leases: self.leases,
        })
    }
}
