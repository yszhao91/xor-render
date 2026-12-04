//! 无Result提交已固定的完整计划；空帧单独保留权威重建请求。
use super::{
    allocation, bank,
    cache::HdrCurrent,
    plan::{EnvironmentFramePlan, PlanAction},
    state::EnvironmentState,
};
use crate::{canvas_wgpu::uploads::FrameUploads, production::EnvironmentDiagnostics};

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn commit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: EnvironmentFramePlan,
    ) {
        debug_assert!(
            plan.new_capacity_bytes <= self.budget.used_bytes(),
            "计划票据须保持到实际提交"
        );
        if let PlanAction::NoRender { rebuild_requested } = &plan.action {
            self.commit_no_render(*rebuild_requested);
            return;
        }
        if let PlanAction::Bounded(bounded) = &plan.action {
            if !bounded.has_views {
                self.stream.replay = bounded.replay;
                self.stream.graph = None;
                self.scheduled_range = None;
                self.commit_no_render(bounded.rebuild);
                return;
            }
        }
        self.scheduled_cook = None;
        self.scheduled_range = None;
        self.last = EnvironmentDiagnostics {
            recorded: true,
            supported_sampling: self.capabilities.sampling_supported,
            supported_cook: self.capabilities.cook_supported && self.capabilities.hdr_enabled,
            cook_required: plan.cook_required,
            recipe_count: plan.recipe_count,
            evaluation_count: plan.evaluation_count,
            ..Default::default()
        };
        match plan.action {
            PlanAction::BoundedIdle { replay } => {
                self.stream.replay = replay;
                self.stream.graph = None;
            }
            PlanAction::Bounded(plan) => {
                self.commit_bounded(device, queue, encoder, uploads, *plan)
            }
            PlanAction::NoRender { .. } => unreachable!(),
            PlanAction::Legacy { mode } => {
                self.mode = mode;
                self.hdr = None;
                self.hdr_asset = None;
            }
            PlanAction::Fallback {
                bank: new_bank,
                replacement_params,
                parameters,
                copy_parameters,
                version_id,
                mode,
            } => {
                if let Some(tickets) = new_bank {
                    self.bank = Some(bank::create(device, queue, parameters, tickets));
                }
                let bank = self.bank.as_mut().expect("采样fallback已在纯计划准入");
                if let Some(lease) = replacement_params {
                    bank.params = allocation::params(device, &parameters, lease);
                } else if copy_parameters {
                    uploads.retain_resource(bank.params.lease.clone());
                    uploads.write(
                        encoder,
                        &bank.params.buffer,
                        0,
                        bytemuck::bytes_of(&parameters),
                    );
                    self.last.params_uploaded_bytes = 64;
                    self.last.scalar_updates = 1;
                }
                bank.parameters = parameters;
                self.mode = mode;
                self.hdr = None;
                self.hdr_asset = None;
                self.version_id = version_id;
                if version_id >= self.next_version {
                    self.next_version = version_id + 1;
                }
            }
            PlanAction::ReuseHdr {
                version,
                scratch,
                parameters,
                copy_parameters,
            } => {
                if copy_parameters {
                    uploads.retain_resource(version.params.lease.clone());
                    uploads.write(
                        encoder,
                        &version.params.buffer,
                        0,
                        bytemuck::bytes_of(&parameters),
                    );
                    self.last.params_uploaded_bytes = 64;
                    self.last.scalar_updates = 1;
                }
                self.mode = crate::canvas_scene::EnvironmentMode::HdrIbl;
                self.version_id = version.version_id;
                // Ready观察已由plan固定；即使callback此时完成，也保留本次获准Cook。
                let persistent = self
                    .hdr
                    .as_ref()
                    .and_then(|current| current.scratch.clone());
                self.scheduled_cook = scratch.clone();
                self.hdr = Some(HdrCurrent {
                    version,
                    scratch: scratch.or(persistent),
                    parameters,
                });
            }
            PlanAction::ReplaceHdr(plan) => {
                self.mode = crate::canvas_scene::EnvironmentMode::HdrIbl;
                self.commit_hdr(device, queue, encoder, uploads, *plan);
            }
        }
        self.authoritative_rebuild_required = false;
        self.last.actual_mode = self.mode;
        self.last.dfg_cook_required = self.dfg_cook_required();
    }
}

impl EnvironmentState {
    pub(super) fn commit_no_render(&mut self, rebuild_requested: bool) {
        let snapshot = self.stats();
        self.scheduled_cook = None;
        self.scheduled_range = None;
        self.authoritative_rebuild_required |= rebuild_requested;
        // 当前空帧没有执行事件；保持当前模式/Ready/源描述，不把历史Cook算成本帧。
        self.last = EnvironmentDiagnostics {
            supported_sampling: self.capabilities.sampling_supported,
            supported_cook: self.capabilities.cook_supported && self.capabilities.hdr_enabled,
            actual_mode: self.mode,
            ready: snapshot.ready,
            source_size: snapshot.source_size,
            source_cube_size: snapshot.source_cube_size,
            memory: snapshot.memory,
            maximum_absolute_quantization_error: snapshot.maximum_absolute_quantization_error,
            maximum_relative_quantization_error: snapshot.maximum_relative_quantization_error,
            ..Default::default()
        };
    }
}
