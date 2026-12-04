//! 冷Ready值变化才COW银行，稳定帧不扫描/上传；旧编码读者保留原分配票据。
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
    uploads::FrameUploads,
};
use std::{num::NonZeroU64, sync::Arc};

pub(in crate::canvas_wgpu::scene::materials) struct BankOwner {
    pub(in crate::canvas_wgpu::scene::materials) buffer: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene::materials) lease: ResourceLease,
    cells: Arc<[[u32; 4]]>,
    storage: bool,
    uniform_alignment: u32,
}
pub(in crate::canvas_wgpu::scene::materials) enum BankPlan {
    Reuse(Arc<BankOwner>),
    Create {
        cells: Arc<[[u32; 4]]>,
        storage: bool,
        lease: ResourceLease,
    },
}
impl BankPlan {
    pub(in crate::canvas_wgpu::scene::materials) fn graph(&self) -> (u64, u64, bool) {
        match self {
            Self::Reuse(o) => o.graph(),
            Self::Create { lease, .. } => (lease.id(), lease.bytes(), true),
        }
    }
    pub(in crate::canvas_wgpu::scene::materials) fn prepare(
        old: Option<&Arc<BankOwner>>,
        cells: Arc<[[u32; 4]]>,
        storage: bool,
        budget: &ResourceBudget,
        limits: &wgpu::Limits,
    ) -> Result<Self, CanvasRenderError> {
        if let Some(old) = old.filter(|o| o.storage == storage && o.cells == cells) {
            return Ok(Self::Reuse(old.clone()));
        }
        let bytes = std::mem::size_of_val(cells.as_ref()) as u64;
        let limit = if storage {
            limits
                .max_buffer_size
                .min(limits.max_storage_buffer_binding_size)
        } else {
            limits.max_buffer_size
        };
        if bytes == 0 || bytes > limit {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "命名参数银行",
                required_bytes: bytes,
                max_bytes: limit,
            });
        }
        let mut reservation = budget
            .reserve(bytes)
            .map_err(|e| super::super::budget_error(e, bytes))?;
        let lease = reservation
            .lease(bytes)
            .map_err(|e| super::super::budget_error(e, bytes))?;
        Ok(Self::Create {
            cells,
            storage,
            lease,
        })
    }
    pub(in crate::canvas_wgpu::scene::materials) fn staging_bytes(&self) -> u64 {
        match self {
            Self::Reuse(_) => 0,
            Self::Create { lease, .. } => lease.bytes(),
        }
    }
    pub(in crate::canvas_wgpu::scene::materials) fn commit(
        self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> Arc<BankOwner> {
        match self {
            Self::Reuse(owner) => owner,
            Self::Create {
                cells,
                storage,
                lease,
            } => {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor唯一命名材质参数银行"),
                    size: lease.bytes(),
                    usage: wgpu::BufferUsages::COPY_DST
                        | if storage {
                            wgpu::BufferUsages::STORAGE
                        } else {
                            wgpu::BufferUsages::UNIFORM
                        },
                    mapped_at_creation: false,
                });
                uploads.write_named_parameters(
                    encoder,
                    &buffer,
                    &lease,
                    bytemuck::cast_slice(cells.as_ref()),
                );
                Arc::new(BankOwner {
                    buffer,
                    lease,
                    cells,
                    storage,
                    uniform_alignment: device.limits().min_uniform_buffer_offset_alignment,
                })
            }
        }
    }
}
impl BankOwner {
    pub(in crate::canvas_wgpu::scene::materials) fn graph(&self) -> (u64, u64, bool) {
        (self.lease.id(), self.lease.bytes(), false)
    }
    pub(in crate::canvas_wgpu::scene::materials) fn cells(&self) -> Arc<[[u32; 4]]> {
        self.cells.clone()
    }
    pub(in crate::canvas_wgpu::scene::materials) fn entry(
        &self,
        descriptor: [u32; 4],
    ) -> wgpu::BindGroupEntry<'_> {
        let offset = if self.storage {
            0
        } else {
            u64::from(descriptor[0]) * 16
        };
        assert!(descriptor[1] <= 32);
        assert!(self.storage || offset + 512 <= self.buffer.size());
        assert!(self.storage || offset % u64::from(self.uniform_alignment) == 0);
        wgpu::BindGroupEntry {
            binding: 41,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.buffer,
                offset,
                size: if self.storage {
                    None
                } else {
                    NonZeroU64::new(512)
                },
            }),
        }
    }
}
pub(in crate::canvas_wgpu::scene) fn layout_entry(storage: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 41,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: if storage {
                wgpu::BufferBindingType::Storage { read_only: true }
            } else {
                wgpu::BufferBindingType::Uniform
            },
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(if storage { 16 } else { 512 }),
        },
        count: None,
    }
}
