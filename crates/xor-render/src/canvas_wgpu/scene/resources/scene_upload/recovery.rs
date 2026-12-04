//! 完整恢复最后身份准入与已获准初始实例构造；正常计划不改变身份域。
use super::{CanvasRenderError, SceneResourceBase, SceneResourcePlan};
use crate::canvas_wgpu::scene::instance_buffers::InstanceBuffers;

impl SceneResourcePlan {
    /// 创建真实空页前消费本次获准seed，继续同一个预算account而非重置账本。
    pub(in crate::canvas_wgpu::scene) fn create_geometry_recovery_pages(
        &mut self,
        device: &wgpu::Device,
    ) -> super::super::geometry_pages::GeometryPages {
        self.geometry_plan.create_recovery_pages(device)
    }

    /// 所有资源预算与总暂存通过后、历史重放/重建之前调用；耗尽返回结构化错误。
    pub(in crate::canvas_wgpu) fn admit_recovery_scope(&mut self) -> Result<(), CanvasRenderError> {
        if self.base == SceneResourceBase::AuthoritativeRebuild {
            self.instance_plan.admit_recovery_scope()?;
        }
        Ok(())
    }

    /// 使用计划布局及同一身份域，禁止由恢复构造再次分配 scope。
    pub(in crate::canvas_wgpu::scene) fn create_initial_instance_buffers(
        &mut self,
        device: &wgpu::Device,
    ) -> InstanceBuffers {
        assert_eq!(
            self.base,
            SceneResourceBase::AuthoritativeRebuild,
            "仅恢复计划可创建空基线"
        );
        self.instance_plan.create_initial_buffers(device)
    }
}
