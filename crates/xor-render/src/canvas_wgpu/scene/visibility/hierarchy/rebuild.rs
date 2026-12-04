//! 完整快照兼容重排时只替换空间资源版本，保留既有可见目录/输出缓冲。
use super::super::GpuVisibility;
use super::{HierarchyState, SpatialTree};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{bounds::SceneBounds, mesh::SceneMesh},
};

#[cfg(test)]
#[path = "rebuild_tests.rs"]
mod tests;

/// 兼容重排的CPU树版本；无GPU句柄，创建必须由调用方放在全部准入之后。
pub(in crate::canvas_wgpu::scene) struct SpatialRebuildPlan {
    pub(in crate::canvas_wgpu::scene) capacity_bytes: u64,
    /// 替换后的原可见性单版本总容量，含保留目录/扫描/固定参数。
    pub(in crate::canvas_wgpu::scene) visibility_capacity_bytes: u64,
    /// mapped-at-creation初始化沿用原路径，不计作FrameUploads Copy暂存。
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
    tree: SpatialTree,
    stats_offset: u64,
}

/// 只有此获准版本可以创建树；旧树owner仍收费时不提前抵扣其容量。
pub(in crate::canvas_wgpu::scene) struct AdmittedSpatialRebuildPlan {
    pub(in crate::canvas_wgpu::scene) visibility_capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
    plan: SpatialRebuildPlan,
    lease: crate::canvas_wgpu::resource_budget::ResourceLease,
}

impl SpatialRebuildPlan {
    fn new(
        limits: &wgpu::Limits,
        tree: SpatialTree,
        old_roots: u32,
        old_capacity: u64,
        scene_capacity: u64,
        stats_offset: u64,
        budget: u64,
    ) -> Result<Self, CanvasRenderError> {
        // roots固定才能继续使用原scratch中的逐视图stats段及既有遍历/可见输出布局。
        assert_eq!(
            tree.roots.len() as u32,
            old_roots,
            "兼容更新必须保持原绘制目录容量"
        );
        let capacity_bytes = tree.gpu_bytes();
        let max_bytes = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        if capacity_bytes > max_bytes {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "重排空间节点/排列",
                required_bytes: capacity_bytes,
                max_bytes,
            });
        }
        let visibility_capacity_bytes = scene_capacity
            .checked_sub(old_capacity)
            .and_then(|retained| retained.checked_add(capacity_bytes))
            .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "重排空间可见性容量算术",
                required_bytes: u64::MAX,
                max_bytes: u64::MAX - 1,
            })?;
        if visibility_capacity_bytes > budget {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "重排空间可见性容量",
                required_bytes: visibility_capacity_bytes,
                max_bytes: budget,
            });
        }
        Ok(Self {
            capacity_bytes,
            visibility_capacity_bytes,
            staging_bytes: 0,
            tree,
            stats_offset,
        })
    }

    /// 纯CPU树准备时间；可在消费计划之前读取，创建不会重新构树。
    pub(in crate::canvas_wgpu::scene) fn build_cpu_ns(&self) -> u64 {
        self.tree.build_cpu_ns
    }
}

impl AdmittedSpatialRebuildPlan {
    pub(in crate::canvas_wgpu::scene) fn build_cpu_ns(&self) -> u64 {
        self.plan.build_cpu_ns()
    }

    /// 全部容量及uploads.prepare通过后创建新树，保留既有scan stats偏移。
    pub(in crate::canvas_wgpu::scene) fn create(self, device: &wgpu::Device) -> HierarchyState {
        debug_assert_eq!(self.plan.capacity_bytes, self.plan.tree.gpu_bytes());
        HierarchyState::new(device, self.plan.tree, self.plan.stats_offset, self.lease)
    }
}

impl GpuVisibility {
    pub(in crate::canvas_wgpu::scene) fn plan_spatial_rebuild(
        &self,
        limits: &wgpu::Limits,
        mesh: &SceneMesh,
        bounds: &SceneBounds,
    ) -> Result<Option<AdmittedSpatialRebuildPlan>, CanvasRenderError> {
        let Some(scene) = &self.scene else {
            return Ok(None);
        };
        let Some(old) = &scene.hierarchy else {
            return Ok(None);
        };
        let tree = SpatialTree::build(mesh, bounds);
        let plan = SpatialRebuildPlan::new(
            limits,
            tree,
            old.roots(),
            old.gpu_capacity_bytes(),
            scene.capacity_bytes,
            scene.scan.bytes,
            self.budget.limit_bytes(),
        )?;
        let lease = super::super::budget::reserve_tree(&self.budget, plan.capacity_bytes)?;
        Ok(Some(AdmittedSpatialRebuildPlan {
            visibility_capacity_bytes: plan.visibility_capacity_bytes,
            staging_bytes: plan.staging_bytes,
            plan,
            lease,
        }))
    }
}
