//! 基础Visible族在原ProgramBudget内单列有限类别，不占可选额度或声称GPU字节。
use super::{ProgramBudget, SceneProgramDiagnostics};
use crate::canvas_wgpu::CanvasRenderError;
#[derive(Clone, Copy, Default)]
pub(in crate::canvas_wgpu::scene::program_preparation) struct RequiredReceipt {
    pub(in crate::canvas_wgpu::scene::program_preparation) pipelines: u32,
    pub(in crate::canvas_wgpu::scene::program_preparation) cpu_ns: u64,
}
impl ProgramBudget {
    pub(in crate::canvas_wgpu::scene::program_preparation) fn admit_required(
        &self,
        prepared: u32,
        requested: u32,
        legacy: bool,
    ) -> Result<RequiredReceipt, CanvasRenderError> {
        let limit = if legacy { 8 } else { 4 };
        let factor = if legacy { 2 } else { 1 };
        // Legacy 的同槽两个环境模式须成对收费，数量来自原 Surface 有效掩码。
        if !prepared.is_multiple_of(factor)
            || !requested.is_multiple_of(factor)
            || !prepared.checked_add(requested).is_some_and(|n| n <= limit)
        {
            return Err(CanvasRenderError::ProgramPreparationFailed {
                stage: "required visible surface capacity",
                reason: "基础Visible族数量超过原固定工厂上限".into(),
            });
        }
        Ok(RequiredReceipt {
            pipelines: requested,
            cpu_ns: 0,
        })
    }
    pub(in crate::canvas_wgpu::scene::program_preparation) fn observe_required(
        &mut self,
        receipt: RequiredReceipt,
        failed: bool,
    ) {
        if receipt.pipelines != 0 {
            self.required_attempts = self.required_attempts.saturating_add(1);
            self.required_cpu_ns = self.required_cpu_ns.saturating_add(receipt.cpu_ns);
            self.required_failures = self.required_failures.saturating_add(u64::from(failed));
        }
    }
    pub(in crate::canvas_wgpu::scene::program_preparation) fn snapshot_required(
        &self,
        out: &mut SceneProgramDiagnostics,
        prepared: u32,
        capable: bool,
        legacy: bool,
        receipt: RequiredReceipt,
    ) {
        out.required_visible_prepared_pipelines = prepared;
        out.required_visible_pipeline_limit = if !capable {
            0
        } else if legacy {
            8
        } else {
            4
        };
        out.required_visible_frame_created_pipelines = receipt.pipelines;
        out.required_visible_frame_factory_cpu_ns = receipt.cpu_ns;
        out.required_visible_creation_attempts = self.required_attempts;
        out.required_visible_total_factory_cpu_ns = self.required_cpu_ns;
        out.required_visible_compilation_failures = self.required_failures;
    }
}
