//! 获准实例布局的初始 GPU 缓冲构造。
use super::super::{gpu_scene::GpuSceneTables, instance_binding::INSTANCE_STRIDE};
use super::InstanceBuffers;

impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        storage: bool,
        visibility: bool,
        limit: u64,
    ) -> Self {
        if storage {
            Self::SceneTables(Box::new(GpuSceneTables::new(device, visibility, limit)))
        } else {
            let (budget, lease) = crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(
                limit,
                INSTANCE_STRIDE,
            );
            Self::new_attributes_admitted(device, budget, lease)
        }
    }

    pub(super) fn new_attributes_admitted(
        device: &wgpu::Device,
        budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
        lease: crate::canvas_wgpu::resource_budget::ResourceLease,
    ) -> Self {
        debug_assert_eq!(lease.bytes(), INSTANCE_STRIDE);
        Self::Attributes {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Xor scene instance attributes ABI v4"),
                size: INSTANCE_STRIDE,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            capacity: INSTANCE_STRIDE,
            used: 0,
            lease,
            budget,
        }
    }
}
