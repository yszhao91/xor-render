//! 真实 Compute 可见索引到主图 indexed-indirect 消费；每视口独立输出，编码顺序共享资源。
use crate::canvas_wgpu::initialization::timing::CreationTiming;
mod budget;
mod catalog;
pub(super) mod compute;
pub(super) mod distance;
mod execution;
mod hierarchy;
mod indirect_mode;
pub(super) mod lod;
mod memory;
mod params;
mod phases;
pub(super) mod raster;
mod reuse;
pub(super) mod scan;
pub(super) mod shader_source;
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu) use budget::validate_seed_budget;
pub(in crate::canvas_wgpu::scene) use catalog::VisibilityMeshPlan;
pub(super) use catalog::VisibilityScene;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use catalog::VisibilityTestBuffers;
pub(in crate::canvas_wgpu) use hierarchy::{SpatialFramePlan, SpatialMaintenancePlan};
pub(in crate::canvas_wgpu::scene) use hierarchy::{SpatialRebuildPlan, SpatialRefit};
pub(in crate::canvas_wgpu) use indirect_mode::IndirectIndexMode;
pub(super) use raster::VisiblePipelines;

pub(super) struct GpuVisibility {
    compute: compute::VisibilityCompute,
    hierarchy_compute: Option<hierarchy::HierarchyCompute>,
    params: wgpu::Buffer,
    uniform_stride: u64,
    params_lease: crate::canvas_wgpu::resource_budget::ResourceLease,
    budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
    index_mode: IndirectIndexMode,
    maintenance: hierarchy::maintenance::MaintenanceState,
    spatial_frame: Option<hierarchy::coarse::SpatialFrameOwner>,
    pub(super) scene: Option<VisibilityScene>,
}

/// 只启用获准的 Storage/Compute 限制；GL 的降级能力需适配器契约，暂保留直接路径。
pub(in crate::canvas_wgpu) fn supported(device: &wgpu::Device) -> bool {
    let limits = device.limits();
    super::instance_binding::storage_instances(device)
        && limits.max_storage_buffers_per_shader_stage >= 7
        && limits.max_bindings_per_bind_group >= 9
        && limits.max_bind_groups >= 4
        && limits.max_compute_invocations_per_workgroup >= 64
        && limits.max_compute_workgroup_size_x >= 64
        && limits.max_compute_workgroup_storage_size >= 256
        && limits.max_compute_workgroups_per_dimension > 0
        && device.adapter_info().backend != wgpu::Backend::Gl
}

impl GpuVisibility {
    /// 真实生产camera与caster共账本；固定种子先收费，欠额时不创建GPU资源。
    pub(super) fn new_with_budget(
        device: &wgpu::Device,
        budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
        spatial: bool,
        index_mode: IndirectIndexMode,
        timing: Option<&mut CreationTiming>,
    ) -> Result<Self, crate::canvas_wgpu::CanvasRenderError> {
        let bytes = budget::uniform_stride(device) * super::MAX_VIEWPORTS as u64;
        let params_lease = budget::reserve(&budget, bytes)?
            .lease(bytes)
            .expect("独立固定种子不能超过已经获准的同次reservation");
        Ok(Self::create(
            device,
            budget,
            params_lease,
            spatial,
            index_mode,
            timing,
        ))
    }

    fn create(
        device: &wgpu::Device,
        budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
        params_lease: crate::canvas_wgpu::resource_budget::ResourceLease,
        spatial: bool,
        index_mode: IndirectIndexMode,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let uniform_stride = budget::uniform_stride(device);
        Self {
            compute: compute::VisibilityCompute::new_with_mode(
                device,
                index_mode,
                timing.as_deref_mut(),
            ),
            hierarchy_compute: spatial.then(|| {
                hierarchy::HierarchyCompute::new_with_mode(
                    device,
                    index_mode,
                    timing.as_deref_mut(),
                )
            }),
            params: CreationTiming::factory(
                timing,
                "visibility",
                "visibility_resources",
                "resource_factory",
                "parameters",
                || {
                    device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Xor per-view GPU culling parameters"),
                        size: uniform_stride * super::MAX_VIEWPORTS as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    })
                },
            ),
            uniform_stride,
            params_lease,
            budget,
            index_mode,
            maintenance: Default::default(),
            spatial_frame: None,
            scene: None,
        }
    }
}

// 同一二维dispatch布局供共享LOD和地形三个kernel使用。
pub(in crate::canvas_wgpu::scene) use execution::dispatch;
