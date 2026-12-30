//! 可见性GPU资源版本与纯CPU目录计划的轻量入口；创建只能发生在调用方准入之后。
use super::super::mesh::SceneMesh;
use super::GpuVisibility;
use crate::canvas_wgpu::CanvasRenderError;

#[cfg(test)]
mod alias_tests;
mod aliases;
#[cfg(test)]
mod budget_tests;
mod create;
pub(in crate::canvas_wgpu::scene) mod depth;
#[cfg(test)]
mod indirect_tests;
mod layout;
mod order;
mod plan;
#[cfg(test)]
mod test_buffers;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use test_buffers::VisibilityTestBuffers;

pub(in crate::canvas_wgpu::scene) use plan::AdmittedVisibilityMeshPlan as VisibilityMeshPlan;

pub(in crate::canvas_wgpu::scene) struct VisibilityScene {
    pub(in crate::canvas_wgpu::scene) hierarchy: Option<super::hierarchy::HierarchyState>,
    pub(super) order_instances: std::ops::Range<u32>,
    pub(super) previous: super::reuse::VisibilityHistory,
    pub(super) scan: super::scan::ScanLayout,
    pub(super) scratch: wgpu::Buffer,
    pub(super) scan_stages: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) depth_runs: Vec<depth::DepthRun>,
    pub(super) catalog: wgpu::Buffer,
    pub(super) visible: wgpu::Buffer,
    pub(super) args: wgpu::Buffer,
    /// 与原Args实际版本闭合；旧命令持原资源票据，不在NoRender伪造新输出。
    pub(in crate::canvas_wgpu::scene) draw_count: Option<super::super::draw_count::GpuDrawCount>,
    pub(super) draw_bindings: wgpu::BindGroup,
    // BindGroup保持GPU引用；提交后CPU不额外保存另一份批次/偏移表。
    pub(super) draw_stride: u64,
    pub(super) candidates: u32,
    pub(super) bins: u32,
    pub(super) index_mode: super::IndirectIndexMode,
    pub(in crate::canvas_wgpu::scene) capacity_bytes: u64,
    // GPU句柄/BG先释放；凭证不额外强持GPU资源，最后owner才退款。
    pub(super) leases: super::budget::DirectoryLeases,
}

impl VisibilityScene {
    pub(in crate::canvas_wgpu::scene) fn hlod_catalog(
        &self,
    ) -> (
        &wgpu::Buffer,
        &crate::canvas_wgpu::resource_budget::ResourceLease,
    ) {
        (&self.catalog, &self.leases.catalog)
    }
}
#[cfg(test)]
impl VisibilityScene {
    /// 只读句柄用于准入拒绝的资源身份对照；不暴露生产资源或虚构创建计数。
    pub(in crate::canvas_wgpu::scene) fn test_admission_buffers(&self) -> VisibilityTestBuffers {
        VisibilityTestBuffers::new(self)
    }
}

impl GpuVisibility {
    /// 验证限制并准备CPU数据与整批预算凭证；uploads.prepare成功后才能创建GPU资源。
    pub(in crate::canvas_wgpu::scene) fn plan_mesh(
        &self,
        limits: &wgpu::Limits,
        mesh: &SceneMesh,
        bounds: &super::super::bounds::SceneBounds,
    ) -> Result<VisibilityMeshPlan, CanvasRenderError> {
        super::budget::validate_seed(&self.budget)?;
        plan::VisibilityMeshPlan::new_with_mode(
            limits,
            mesh,
            bounds,
            self.uniform_stride,
            self.budget.limit_bytes(),
            self.hierarchy_compute.is_some(),
            self.index_mode,
        )?
        .admit(&self.budget)
    }
}
