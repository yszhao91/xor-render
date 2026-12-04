//! 基础Direct有限槽属于原ProgramBudget，独立于optional128与Visible4/8。
use super::{ProgramBudget, SceneProgramDiagnostics};
use crate::canvas_wgpu::CanvasRenderError;

#[derive(Clone, Copy, Default)]
pub(in crate::canvas_wgpu::scene::program_preparation) struct DirectReceipt {
    pub(in crate::canvas_wgpu::scene::program_preparation) mask: u8,
    pub(in crate::canvas_wgpu::scene::program_preparation) pipelines: u32,
    pub(in crate::canvas_wgpu::scene::program_preparation) cpu_ns: u64,
}

impl ProgramBudget {
    pub(in crate::canvas_wgpu::scene::program_preparation) fn admit_direct(
        &self,
        prepared: u8,
        requested: u8,
        legacy: bool,
    ) -> Result<DirectReceipt, CanvasRenderError> {
        let factor = if legacy { 2 } else { 1 };
        let count = requested.count_ones().checked_mul(factor);
        if (prepared | requested) & !0b1111 != 0
            || prepared & requested != 0
            || !prepared
                .count_ones()
                .checked_mul(factor)
                .and_then(|n| count.and_then(|c| n.checked_add(c)))
                .is_some_and(|n| n <= 4 * factor)
        {
            return Err(CanvasRenderError::ProgramPreparationFailed {
                stage: "required direct surface capacity",
                reason: "基础Direct槽重叠或超出原四手性工厂上限".into(),
            });
        }
        Ok(DirectReceipt {
            mask: requested,
            pipelines: count.unwrap(),
            cpu_ns: 0,
        })
    }

    pub(in crate::canvas_wgpu::scene::program_preparation) fn observe_direct(
        &mut self,
        receipt: DirectReceipt,
        failed: bool,
    ) {
        if receipt.pipelines != 0 {
            self.direct_attempts = self.direct_attempts.saturating_add(1);
            self.direct_cpu_ns = self.direct_cpu_ns.saturating_add(receipt.cpu_ns);
            self.direct_failures = self.direct_failures.saturating_add(u64::from(failed));
        }
    }

    pub(in crate::canvas_wgpu::scene::program_preparation) fn snapshot_direct(
        &self,
        out: &mut SceneProgramDiagnostics,
        prepared: u8,
        legacy: bool,
        receipt: DirectReceipt,
    ) {
        out.required_direct_recorded = true;
        out.required_direct_prepared_mask = prepared;
        out.required_direct_prepared_pipelines = prepared.count_ones() * if legacy { 2 } else { 1 };
        out.required_direct_pipeline_limit = if legacy { 8 } else { 4 };
        out.required_direct_frame_created_mask = receipt.mask;
        out.required_direct_frame_created_pipelines = receipt.pipelines;
        out.required_direct_frame_factory_cpu_ns = receipt.cpu_ns;
        out.required_direct_creation_attempts = self.direct_attempts;
        out.required_direct_total_factory_cpu_ns = self.direct_cpu_ns;
        out.required_direct_compilation_failures = self.direct_failures;
    }
}

#[cfg(test)]
mod tests;
