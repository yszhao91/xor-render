//! 所有域已准入后应用一次完整动作；旧A持续显示，候选完整之前不接FS。
use super::super::{bank, cache::HdrCurrent, hdr_commit::CreatedHdr, state::EnvironmentState};
use super::{
    parameters::{copy_parameters, with_parameters},
    plan::{BoundedFramePlan, CandidateAction},
    state::Candidate,
};
use crate::{canvas_scene::EnvironmentMode, canvas_wgpu::uploads::FrameUploads};
use std::sync::atomic::Ordering;

impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene::environment) fn commit_bounded(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        mut plan: BoundedFramePlan,
    ) {
        self.stream.replay = plan.replay;
        self.stream.graph = None;
        if !plan.has_views {
            self.commit_no_render(plan.rebuild);
            return;
        }
        self.stream.desired = plan.desired;
        self.stream.defer_reason = plan.defer_reason;
        self.stream.minimum_required = plan.minimum_required;
        if let Some(descriptor) = plan.request_descriptor.take() {
            self.stream.request_cache = Some(descriptor);
        } else if self
            .stream
            .request_cache
            .as_ref()
            .is_some_and(|cached| Some(&cached.identity) != self.stream.desired.as_ref())
        {
            self.stream.request_cache = None;
        }
        if let Some(tickets) = plan.bank.take() {
            self.bank = Some(bank::create(
                device,
                queue,
                plan.parameters.parameters,
                tickets,
            ));
            self.stream.active_parameter_receipt = None;
        }
        match plan.action {
            CandidateAction::Keep => self.apply_candidate_progress(plan.progress),
            CandidateAction::Install(new) => {
                let CreatedHdr {
                    version,
                    scratch,
                    asset,
                    parameters,
                } = self.create_hdr_resources(device, queue, *new);
                uploads.retain_resource(version.params.lease.clone());
                let data: &[u8; 64] = bytemuck::bytes_of(&parameters)
                    .try_into()
                    .expect("参数ABI64B");
                let receipt =
                    uploads.write_environment_params(encoder, &version.params.buffer, data);
                let version_id = version.version_id;
                let total = scratch.plan.recipes.len();
                self.stream.candidate = Some(Candidate {
                    current: HdrCurrent {
                        version,
                        scratch: Some(scratch),
                        parameters,
                    },
                    asset,
                    parameter_receipt: receipt,
                    source_rows_completed: 0,
                    recipe_prefix_completed: 0,
                    batch: None,
                    total_recipes: total,
                });
                self.next_version = version_id + 1;
                self.stream.repeated_cooks.store(0, Ordering::Relaxed);
                self.last.source_updates = 1;
                self.last.params_uploaded_bytes += 64;
            }
            CandidateAction::Retire => {
                self.stream.candidate = None;
                if plan.mode != EnvironmentMode::HdrIbl {
                    self.hdr = None;
                    self.hdr_asset = None;
                    self.stream.active_parameter_receipt = None;
                }
            }
            CandidateAction::Promote => {
                self.apply_candidate_progress(plan.progress);
                let mut candidate = self.stream.candidate.take().expect("纯计划完整候选存在");
                candidate.current.version.completion.completed();
                candidate.current.version.dfg.completion.completed();
                candidate.current.scratch = None;
                self.stream.active_parameter_receipt = Some(candidate.parameter_receipt);
                self.version_id = candidate.current.version.version_id;
                self.dfg = Some(candidate.current.version.dfg.clone());
                self.hdr_asset = Some(candidate.asset.clone());
                self.hdr = Some(candidate.current);
            }
        }
        if let Some(lease) = plan.parameters.lease.take() {
            let (binding, receipt) =
                copy_parameters(device, encoder, uploads, &plan.parameters.parameters, lease);
            if let Some(current) = &mut self.hdr {
                current.version = with_parameters(&current.version, binding);
            } else {
                self.bank.as_mut().expect("获准参数有bank或active").params = binding;
            }
            self.stream.active_parameter_receipt = Some(receipt);
            self.last.params_uploaded_bytes += 64;
            self.last.scalar_updates = 1;
        }
        if let Some(current) = &mut self.hdr {
            current.parameters = plan.parameters.parameters;
        } else if let Some(bank) = &mut self.bank {
            bank.parameters = plan.parameters.parameters;
        }
        if plan.retry_candidate_parameters {
            let candidate = self.stream.candidate.as_mut().expect("参数重试对象固定");
            let version = &candidate.current.version;
            uploads.retain_resource(version.params.lease.clone());
            let data: &[u8; 64] = bytemuck::bytes_of(&candidate.current.parameters)
                .try_into()
                .expect("参数ABI64B");
            candidate.parameter_receipt =
                uploads.write_environment_params(encoder, &version.params.buffer, data);
            self.last.params_uploaded_bytes += 64;
        }
        if let Some(batch) = plan.batch {
            self.schedule_bounded_batch(
                encoder,
                uploads,
                batch,
                plan.rows,
                plan.access,
                plan.batch_id,
            );
        }
        self.mode = plan.mode;
    }

    fn apply_candidate_progress(
        &mut self,
        progress: Option<super::types::CandidateProgressSnapshot>,
    ) {
        if let (Some(candidate), Some(progress)) = (&mut self.stream.candidate, progress) {
            let advanced = progress.source_rows_completed > candidate.source_rows_completed
                || progress.recipe_prefix_completed > candidate.recipe_prefix_completed;
            candidate.source_rows_completed = progress.source_rows_completed;
            candidate.recipe_prefix_completed = progress.recipe_prefix_completed;
            if advanced {
                candidate.batch = None;
            }
        }
    }
}
