//! 实际资源和凭证只能由同一个私有工厂形成，不能裸Buffer与票据重新配对。
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene) type GeometryPageCapacity = crate::production::GeometryGraphPage;

pub(super) struct GpuGeometryPage {
    pub(super) vertices: wgpu::Buffer,
    pub(super) indices: wgpu::Buffer,
    pub(super) leases: [ResourceLease; 2],
    pub(super) used: [u64; 2],
    pub(super) dynamic: bool,
}

pub(in crate::canvas_wgpu::scene) struct GeometryPages {
    pub(super) budget: ResourceBudget,
    pub(super) pages: Vec<Arc<GpuGeometryPage>>,
    /// 每项由实际Buffer.size建立；与pages同序同寿命，不可独立修改。
    pub(super) capacities: Arc<[GeometryPageCapacity]>,
    /// 仅冷交换时合计，稳态诊断不遍历所有页。
    pub(super) capacity_sum: [u64; 2],
    pub(super) used_sum: [u64; 2],
    pub(super) skinning: Option<Arc<super::super::super::skinning::owners::SkinResources>>,
}

pub(super) enum PlannedPage {
    Reuse(Arc<GpuGeometryPage>),
    Create {
        capacity: GeometryPageCapacity,
        used: [u64; 2],
        leases: [ResourceLease; 2],
        dynamic: bool,
    },
}

/// 所有新页和恢复种子已整批准入；create/commit不能再次reserve。
pub(in crate::canvas_wgpu::scene) struct AdmittedGeometryPagesPlan {
    pub(super) budget: ResourceBudget,
    pub(super) pages: Vec<PlannedPage>,
    pub(super) capacities: Arc<[GeometryPageCapacity]>,
    pub(super) recovery_seeds: Option<[ResourceLease; 2]>,
    pub(super) staging_bytes: u64,
    pub(super) empty: bool,
}

#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct GeometryPageUploadStats {
    pub(in crate::canvas_wgpu::scene) vertex_bytes: u64,
    pub(in crate::canvas_wgpu::scene) index_bytes: u64,
    pub(in crate::canvas_wgpu::scene) reallocations: u32,
}
