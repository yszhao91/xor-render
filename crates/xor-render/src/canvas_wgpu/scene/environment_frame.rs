//! 整帧环境桥；外层只消费纯计划，不直接操作环境缓存和Ready所有者。
use super::{
    SceneRenderer,
    environment::{EnvironmentFramePlan, EnvironmentPlanInputs},
};
use crate::canvas_wgpu::{CanvasRenderError, uploads::FrameUploads};

impl SceneRenderer {
    /// 准备结果安装前检查真实GPU owner的源身份，不创建或预留任何资源。
    pub(in crate::canvas_wgpu) fn validate_prepared_environment_source(
        &self,
        asset: &crate::production::RenderEnvironmentAsset,
    ) -> Result<(), CanvasRenderError> {
        self.environment.validate_owned_source(asset)
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn test_prepared_environment_outputs(
        &self,
    ) -> Option<super::environment::EnvironmentTestOutputs> {
        self.environment.test_outputs()
    }

    /// 当前/恢复共用同一来源合同；拒绝时未来票据自动退还，旧GPU/参数不变。
    pub(in crate::canvas_wgpu) fn plan_environment_frame(
        &self,
        inputs: EnvironmentPlanInputs<'_>,
    ) -> Result<EnvironmentFramePlan, CanvasRenderError> {
        self.environment.plan(inputs)
    }

    /// 消费全域准入之后的环境计划；真实Cook编码仍由实际执行器完成。
    pub(in crate::canvas_wgpu) fn commit_environment_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: EnvironmentFramePlan,
    ) {
        self.environment
            .commit(device, queue, encoder, uploads, plan);
    }

    /// 帧入口观察实际队列callback；不清除取消/空视图留下的独立恢复标记。
    pub(in crate::canvas_wgpu) fn collect_completed_environment(&mut self) {
        self.environment.collect_completed();
    }

    /// Deferred请求仍保留来源dirty，安装候选与实际显示是两种不同确认。
    pub(in crate::canvas_wgpu) fn environment_source_accepted(&self) -> bool {
        self.environment.source_request_accepted()
    }

    /// 宿主可按此事实请求后续可渲染帧；不等待、不执行额外GPU提交。
    pub(in crate::canvas_wgpu) fn environment_update_pending(&self) -> bool {
        self.environment.update_pending()
    }

    pub(in crate::canvas_wgpu) fn bounded_environment_updates(&self) -> bool {
        self.config.environment_update_policy == crate::production::EnvironmentUpdatePolicy::Bounded
    }
}
