//! 预算准入前只准备CPU批次/动态偏移/扫描选择器及空间树；拒绝时无GPU创建。
use super::super::super::{bounds::SceneBounds, mesh::SceneMesh, MAX_VIEWPORTS};
use super::super::hierarchy::SpatialTree;
use super::super::IndirectIndexMode;
use super::layout::VisibilityLayout;
use crate::canvas_wgpu::CanvasRenderError;

pub(in crate::canvas_wgpu::scene) struct VisibilityMeshPlan {
    /// 保留原单版本总数，含GpuVisibility已经持有的固定params；不是全存活版本总额。
    pub(in crate::canvas_wgpu::scene) capacity_bytes: u64,
    /// 原mapped-at-creation初始化不占FrameUploads暂存；不能把GPU容量误算为Copy payload。
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
    pub(super) layout: VisibilityLayout,
    pub(super) depth_runs: Vec<super::depth::DepthRun>,
    pub(super) order_instances: std::ops::Range<u32>,
    pub(super) catalog: Vec<[u32; 8]>,
    pub(super) bases: Vec<u8>,
    pub(super) stages: Vec<u8>,
    pub(super) tree: Option<SpatialTree>,
}

/// 生产创建仅接受持有整批活版本凭证的计划，纯CPU描述不能直接创建GPU资源。
pub(in crate::canvas_wgpu::scene) struct AdmittedVisibilityMeshPlan {
    pub(in crate::canvas_wgpu::scene) capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
    pub(super) plan: VisibilityMeshPlan,
    pub(super) leases: super::super::budget::VisibilityLeases,
}

impl AdmittedVisibilityMeshPlan {
    pub(in crate::canvas_wgpu::scene) fn hlod_catalog_lease(
        &self,
    ) -> &crate::canvas_wgpu::resource_budget::ResourceLease {
        &self.leases.directory.catalog
    }
    /// 配对未来真正Args分配；Count不以同容量冒充同版本资源。
    pub(in crate::canvas_wgpu::scene) fn draw_count_args_lease(
        &self,
    ) -> (&crate::canvas_wgpu::resource_budget::ResourceLease, u64) {
        (
            &self.leases.directory.args,
            self.plan.depth_runs.len() as u64 * super::depth::DepthRun::ARGS_BYTES,
        )
    }
}

impl VisibilityMeshPlan {
    #[cfg(test)]
    pub(super) fn new(
        limits: &wgpu::Limits,
        mesh: &SceneMesh,
        bounds: &SceneBounds,
        stride: u64,
        budget: u64,
        spatial: bool,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_mode(
            limits,
            mesh,
            bounds,
            stride,
            budget,
            spatial,
            IndirectIndexMode::default(),
        )
    }

    /// 先按实际地址模式准备CPU bytes和容量，再进行全活版本准入。
    pub(super) fn new_with_mode(
        limits: &wgpu::Limits,
        mesh: &SceneMesh,
        bounds: &SceneBounds,
        stride: u64,
        budget: u64,
        spatial: bool,
        index_mode: IndirectIndexMode,
    ) -> Result<Self, CanvasRenderError> {
        let mut layout = VisibilityLayout::new_with_mode(
            limits,
            mesh.instances.len() as u64,
            mesh.base_bins.len() as u64,
            stride,
            index_mode,
        )?;
        super::aliases::validate(mesh, layout.candidates)?;
        let tree = spatial.then(|| SpatialTree::build(mesh, bounds));
        let capacity_bytes = layout.capacity_bytes(
            limits,
            tree.as_ref().map_or(0, SpatialTree::gpu_bytes),
            tree.as_ref().map_or(0, SpatialTree::stats_bytes),
            budget,
        )?;
        let mut catalog = Vec::<[u32; 8]>::with_capacity(mesh.base_bins.len().max(1));
        for bin in &mesh.base_bins {
            let batch = &mesh.batches[bin.base_batch as usize];
            let feedback =
                batch.draw_domain == super::super::super::mesh::SceneDrawDomain::VisualFeedback;
            catalog.push([
                batch.instances.start,
                batch.instances.end,
                bin.geometry.triangles.start,
                if feedback {
                    0
                } else {
                    bin.geometry.triangles.end - bin.geometry.triangles.start
                },
                bin.geometry.edges.start,
                if feedback {
                    0
                } else {
                    bin.geometry.edges.end - bin.geometry.edges.start
                },
                0,
                0,
            ]);
        }
        if catalog.is_empty() {
            catalog.push([0; 8]);
        }
        let depth_runs = super::depth::append(
            mesh,
            &mut layout,
            &mut catalog,
            budget - capacity_bytes,
            limits,
        );
        let capacity_bytes = layout.capacity_bytes(
            limits,
            tree.as_ref().map_or(0, SpatialTree::gpu_bytes),
            tree.as_ref().map_or(0, SpatialTree::stats_bytes),
            budget,
        )?;
        let order_instances = if layout.index_mode.global_first_instance() {
            super::order::select(
                mesh,
                layout.bins,
                limits.max_compute_workgroups_per_dimension,
            )
        } else {
            0..0
        };
        let mut bases = vec![0_u8; layout.sizes[3] as usize];
        if !index_mode.global_first_instance() {
            for view in 0..MAX_VIEWPORTS {
                for (bin, row) in mesh.base_bins.iter().enumerate() {
                    let batch = &mesh.batches[row.base_batch as usize];
                    let offset = (view * mesh.base_bins.len() + bin) * stride as usize;
                    let base = view as u32 * layout.candidates + batch.instances.start;
                    bases[offset..offset + 4].copy_from_slice(&base.to_ne_bytes());
                }
            }
        }
        let mut stages = vec![0_u8; layout.selector_bytes as usize];
        for level in 0..super::super::scan::MAX_LEVELS {
            let offset = level * stride as usize;
            stages[offset..offset + 4].copy_from_slice(&(level as u32).to_ne_bytes());
        }
        Ok(Self {
            capacity_bytes,
            staging_bytes: 0,
            layout,
            depth_runs,
            order_instances,
            catalog,
            bases,
            stages,
            tree,
        })
    }
    /// 固定params不重复收费；scratch已含stats，bases即使只在BG里也必须收费。
    pub(super) fn admit(
        self,
        budget: &crate::canvas_wgpu::resource_budget::ResourceBudget,
    ) -> Result<AdmittedVisibilityMeshPlan, CanvasRenderError> {
        let tree_bytes = self.tree.as_ref().map(SpatialTree::gpu_bytes);
        let stats_bytes = self.tree.as_ref().map_or(0, SpatialTree::stats_bytes);
        let sizes = [
            self.layout.scan.bytes + stats_bytes,
            self.layout.selector_bytes,
            self.layout.sizes[2],
            self.layout.sizes[0],
            self.layout.sizes[1],
            self.layout.sizes[3],
        ];
        let leases = super::super::budget::VisibilityLeases::reserve(budget, sizes, tree_bytes)?;
        Ok(AdmittedVisibilityMeshPlan {
            capacity_bytes: self.capacity_bytes,
            staging_bytes: self.staging_bytes,
            plan: self,
            leases,
        })
    }
}
