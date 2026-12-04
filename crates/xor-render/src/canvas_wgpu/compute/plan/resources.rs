mod buffers;
mod groups;
use super::super::{
    images::{ImageOwners, ImageReservations},
    owner::BufferOwner,
    request::{BoundResource, RequestShape},
    types::*,
    PreparedComputeProgram,
};
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, uploads::DeferredStagingPlan, WgpuCanvasRenderer,
};
pub(in crate::canvas_wgpu::compute) use buffers::create as create_buffers;
pub(in crate::canvas_wgpu::compute) use groups::create as create_groups;
use std::sync::{Arc, Mutex};
pub(super) struct Plans<'a> {
    pub leases: Vec<ResourceLease>,
    pub uploads: Vec<DeferredStagingPlan>,
    pub images: ImageReservations,
    pub staging: Option<&'a ResourceLease>,
}
pub(super) struct Created {
    pub buffers: Vec<BufferOwner>,
    pub uploads: Vec<Arc<Mutex<crate::canvas_wgpu::uploads::DeferredStaging>>>,
    pub images: ImageOwners,
    pub bindings: Vec<wgpu::BindGroup>,
    pub staging: Option<wgpu::Buffer>,
}
pub(super) fn create(
    renderer: &WgpuCanvasRenderer,
    program: &PreparedComputeProgram,
    shape: &RequestShape,
    r: &ComputeDispatchRequest,
    plans: Plans<'_>,
) -> Created {
    let device = renderer
        .gpu_context
        .as_ref()
        .expect("已有同Context")
        .device();
    let (buffers, uploads) = buffers::create(
        device,
        &shape.buffers,
        r,
        plans.leases,
        plans.uploads,
        || {
            #[cfg(test)]
            program
                .owner
                .buffer_creation_attempts
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        },
    );
    let images = plans.images.create(device, shape, r, &program.owner);
    let bindings = groups::create(
        device,
        &program.owner.layouts,
        &shape.bindings,
        &buffers,
        &images.views,
        &images.samplers,
    );
    let staging = create_staging(device, plans.staging, || {
        #[cfg(test)]
        program
            .owner
            .buffer_creation_attempts
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });
    Created {
        buffers,
        uploads,
        images,
        bindings,
        staging,
    }
}

pub(in crate::canvas_wgpu::compute) fn create_staging(
    device: &wgpu::Device,
    lease: Option<&ResourceLease>,
    mut observe: impl FnMut(),
) -> Option<wgpu::Buffer> {
    lease.map(|l| {
        observe();
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor author readback"),
            size: l.bytes(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    })
}
