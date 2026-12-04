//! 真实同次票据投影唯一生产图；Texture/view别名不拆成假物理资源。
use super::{
    images::ImageReservations,
    owner::ProgramOwner,
    request::{BoundResource, RequestShape},
    ComputeError as E,
};
use crate::canvas_wgpu::{
    resource_budget::{AllocationIdentity, ResourceLease},
    uploads::DeferredStagingPlan,
};
use crate::production::{
    ComputeGraphBuffer, ComputeGraphCopy, ComputeGraphLayout, ComputeGraphResource,
    ComputeGraphTexture, ComputeGraphTextureCopy,
};
use std::collections::HashMap;
pub(super) fn compile(
    program: &ProgramOwner,
    shape: &RequestShape,
    leases: &[ResourceLease],
    uploads: &[DeferredStagingPlan],
    images: &ImageReservations,
    readback: Option<&ResourceLease>,
) -> Result<crate::production::CompiledProductionGraph, E> {
    let mut directory = HashMap::<AllocationIdentity, u64>::new();
    let mut next = 1u64;
    let mut map = |lease: &ResourceLease| -> u64 {
        *directory
            .entry(lease.allocation_identity())
            .or_insert_with(|| {
                let n = next;
                next += 1;
                n
            })
    };
    let buffer_ids = leases.iter().map(&mut map).collect::<Vec<_>>();
    let texture_ids = images.leases.iter().map(&mut map).collect::<Vec<_>>();
    let target = readback.map(|l| ComputeGraphResource {
        id: map(l),
        bytes: l.bytes(),
    });
    let mut buffers = Vec::new();
    for ((meta, lease), upload) in shape.buffers.iter().zip(leases).zip(uploads) {
        if meta.physical != lease.bytes() || meta.physical != upload.capacity() {
            return Err(E::Invalid("实际buffer预付费用与计划不同".into()));
        }
        let uid = next;
        next += 1;
        buffers.push(ComputeGraphBuffer {
            resource: ComputeGraphResource {
                id: buffer_ids[buffers.len()],
                bytes: lease.bytes(),
            },
            upload: ComputeGraphResource {
                id: uid,
                bytes: upload.capacity(),
            },
            read: false,
            write: false,
        });
    }
    let mut textures = Vec::new();
    for ((meta, lease), plans) in shape
        .images
        .textures
        .iter()
        .zip(&images.leases)
        .zip(&images.uploads)
    {
        if meta.bytes != lease.bytes() || meta.mips.len() != plans.len() {
            return Err(E::Invalid("实际Texture票据/mip上传目录不同".into()));
        }
        let mut uploaded = Vec::new();
        for (m, p) in meta.mips.iter().zip(plans) {
            if m.upload_bytes != p.capacity() {
                return Err(E::Invalid("mip slab未足额预付".into()));
            }
            uploaded.push(ComputeGraphResource {
                id: next,
                bytes: p.capacity(),
            });
            next += 1;
        }
        textures.push(ComputeGraphTexture {
            resource: ComputeGraphResource {
                id: texture_ids[textures.len()],
                bytes: lease.bytes(),
            },
            uploads: uploaded,
            extent: meta.extent,
            read: false,
            write: false,
        });
    }
    for (b, meta) in shape.bindings.iter().zip(&program.bindings) {
        match b.resource {
            BoundResource::Buffer { index, .. } => {
                let (space, _, _) = meta.buffer().expect("原绑定shape已验证");
                match space {
                    xor_xsl::shader_module::ShaderBufferAddressSpace::Uniform => {
                        buffers[index].read = true
                    }
                    xor_xsl::shader_module::ShaderBufferAddressSpace::Storage { read, write } => {
                        buffers[index].read |= read;
                        buffers[index].write |= write;
                    }
                }
            }
            BoundResource::Texture { index, .. } => match meta.ty {
                Some(wgpu::BindingType::StorageTexture { access, .. }) => {
                    textures[index].read |= access != wgpu::StorageTextureAccess::WriteOnly;
                    textures[index].write |= access != wgpu::StorageTextureAccess::ReadOnly;
                }
                _ => textures[index].read = true,
            },
            _ => {}
        }
    }
    let copies = shape
        .reads
        .iter()
        .map(|r| ComputeGraphCopy {
            source: buffer_ids[r.buffer_index],
            source_offset: r.offset,
            size: r.size,
            target_offset: r.staging_offset,
        })
        .collect();
    let texture_copies = shape
        .image_reads
        .iter()
        .map(|r| ComputeGraphTextureCopy {
            source: texture_ids[r.texture],
            target_offset: r.staging_offset,
            padded_bytes: u64::from(r.pitch) * u64::from(r.extent[1]) * u64::from(r.extent[2]),
        })
        .collect();
    crate::production::CompiledProductionGraph::compile_compute(ComputeGraphLayout {
        buffers,
        textures,
        readback: target,
        copies,
        texture_copies,
    })
    .map_err(|e| E::Invalid(e.to_string()))
}
