//! 当前容量只计算实际独立分配一次；live包括计划/旧绑定/宿主编码与在途持票。
use super::state::EnvironmentState;
use crate::production::{
    ENVIRONMENT_COOK_ALGORITHM_REVISION, EnvironmentDiagnostics, EnvironmentMemory,
};
use std::sync::atomic::Ordering;

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn stats(&self) -> EnvironmentDiagnostics {
        let mut stats = self.last.clone();
        // 算法属于实际当前HDR版本；空帧保留版本事实，不伪造本帧Cook事件。
        stats.cook_algorithm_revision = self
            .hdr
            .as_ref()
            .map(|_| ENVIRONMENT_COOK_ALGORITHM_REVISION);
        stats.cook_diffuse_lanes_per_output = self
            .hdr
            .as_ref()
            .map(|hdr| hdr.version.diffuse_dispatch.lanes_per_output());
        let fallback = self.bank.as_ref().map_or(0, |bank| {
            bank.black.lease.bytes() + bank.zero_dfg.lease.bytes() + bank.params.lease.bytes()
        });
        let dfg = self.dfg.as_ref().map_or(0, |dfg| dfg.binding.lease.bytes());
        let mut current = fallback + dfg;
        let mut scratch = 0;
        if let Some(hdr) = &self.hdr {
            current += hdr.version.diffuse.lease.bytes()
                + hdr.version.source_cube.lease.bytes()
                + hdr.version.prefilter.lease.bytes()
                + hdr.version.params.lease.bytes();
            scratch = hdr
                .scratch
                .as_ref()
                .map_or(0, |scratch| scratch.logical_bytes());
            current += scratch;
            stats.source_size = hdr.version.layout.source_extent;
            stats.source_cube_size = hdr.version.layout.source_cube_size;
            stats.ready =
                hdr.version.completion.is_ready() && hdr.version.dfg.completion.is_ready();
            if stats.recorded {
                stats.repeated_cooks = hdr
                    .version
                    .encoded_cooks
                    .load(Ordering::Relaxed)
                    .saturating_sub(1);
            }
            stats.maximum_absolute_quantization_error =
                hdr.version.maximum_absolute_quantization_error;
            stats.maximum_relative_quantization_error =
                hdr.version.maximum_relative_quantization_error;
        } else if stats.recorded {
            // fallback是固定Queue初始化的常量资源，此字段仅表示无需派生Cook。
            stats.ready = true;
        }
        // Charlie独立输出与参数同账本；source Cube已在原HDR收费，不重复求和。
        let (sheen_current, sheen_scratch) = self.sheen_memory();
        current += sheen_current;
        scratch += sheen_scratch;
        stats.sheen_requested = self.sheen.scene_draw_count != 0;
        stats.sheen_energy_ready = self.sheen.energy_ready();
        stats.sheen_environment_ready = self.sheen_binding_snapshot().is_some_and(|s| s.ready);
        stats.sheen_waiting_for_energy = stats.sheen_requested && !stats.sheen_energy_ready;
        stats.sheen_recipe_count = self.sheen.frame_recipes;
        stats.sheen_evaluation_count = self.sheen.frame_evaluations;
        let live = self.budget.used_bytes();
        stats.memory = EnvironmentMemory {
            current_capacity_bytes: current,
            live_capacity_bytes: live,
            // retained不能细分未提交/在途；还可能包含已准入未commit的plan凭证。
            retained_capacity_bytes: live.saturating_sub(current),
            budget_bytes: self.budget.limit_bytes(),
            current_scratch_capacity_bytes: scratch,
            fallback_capacity_bytes: fallback,
        };
        if self.update_policy == crate::production::EnvironmentUpdatePolicy::Bounded {
            stats.memory = self.bounded_memory();
            stats.update = Some(self.bounded_diagnostics(stats.recorded));
            stats.repeated_cooks = self.bounded_repeated_cooks();
            if self.hdr.is_none() {
                stats.ready = self.stream.desired.is_none();
                if let Some(candidate) = &self.stream.candidate {
                    stats.cook_algorithm_revision = Some(ENVIRONMENT_COOK_ALGORITHM_REVISION);
                    stats.cook_diffuse_lanes_per_output = Some(
                        candidate
                            .current
                            .version
                            .diffuse_dispatch
                            .lanes_per_output(),
                    );
                }
            }
        }
        // 两Probe可共享global/彼此Ready source；任何模式都由同票据集合只计一次。
        stats.memory = self.bounded_memory();
        self.fill_probe_diagnostics(&mut stats);
        stats
    }
}
