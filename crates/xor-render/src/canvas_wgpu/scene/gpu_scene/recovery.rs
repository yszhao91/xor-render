//! 完整计划的暂存量与恢复身份域最后准入；不改动现有渲染器或创建 GPU。
use super::{GpuScenePlan, ObjectSlots};
use crate::canvas_wgpu::CanvasRenderError;

impl GpuScenePlan {
    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> Result<u64, CanvasRenderError> {
        let parts = [
            self.bounds
                .as_ref()
                .map_or(Ok(0), |plan| plan.staging_bytes())?,
            self.transforms.staging_bytes()?,
            self.appearances.staging_bytes()?,
            self.references.staging_bytes()?,
            self.metadata.staging_bytes()?,
            self.materials.staging_bytes()?,
        ];
        parts.into_iter().try_fold(0_u64, |sum, bytes| {
            sum.checked_add(bytes)
                .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                    resource: "场景上传暂存算术",
                    required_bytes: u64::MAX,
                    max_bytes: u64::MAX - 1,
                })
        })
    }

    /// 全域预算/总暂存获准后调用；每个待上传副本与 CPU 身份镜像必须同域。
    pub(in crate::canvas_wgpu::scene) fn admit_recovery_scope(
        &mut self,
    ) -> Result<(), CanvasRenderError> {
        self.admit_scope_with(ObjectSlots::admit_scope)
    }

    /// 正常已绑定计划 O(1) 返回；未绑定计划共用恢复的所有副本 stamp。
    /// 测试可注入局部 Atomic，不能重置或比较并行共享生产计数器。
    pub(super) fn admit_scope_with(
        &mut self,
        admit: impl FnOnce(&mut ObjectSlots) -> Result<u32, CanvasRenderError>,
    ) -> Result<(), CanvasRenderError> {
        if self.identities.scope() != 0 {
            return Ok(());
        }
        let scope = admit(&mut self.identities)?;
        for reference in &mut self.references.values {
            reference.scope = scope;
        }
        for meta in &mut self.metadata.values {
            meta.scope = scope;
        }
        Ok(())
    }
}
