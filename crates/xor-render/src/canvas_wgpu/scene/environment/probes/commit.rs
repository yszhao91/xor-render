//! 候选完整晋升与两row参数同一次Scene事务；旧source更新期间继续配旧参数。
use super::super::{
    cache::HdrCurrent,
    hdr_commit::CreatedHdr,
    state::EnvironmentState,
    streaming::{
        completion::CookBatchToken,
        state::{Candidate, PendingBatch},
        types::BatchRange,
    },
};
use super::{
    plan::{CandidateAction, EnvironmentProbePlan},
    state::{ProbeCandidate, ProbeScheduled},
};
use crate::canvas_wgpu::uploads::{EnvironmentSourceRows, FrameUploads};

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn commit_reflection_probes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        mut plan: EnvironmentProbePlan,
    ) {
        self.probes.scheduled = None;
        self.probes.diagnostics = plan.diagnostics.clone();
        if !plan.render {
            return;
        }
        match plan.action {
            CandidateAction::Keep => {
                if let (Some(candidate), Some(progress)) =
                    (&mut self.probes.candidate, plan.progress)
                {
                    let advanced = progress.source_rows_completed
                        > candidate.work.source_rows_completed
                        || progress.recipe_prefix_completed
                            > candidate.work.recipe_prefix_completed;
                    candidate.work.source_rows_completed = progress.source_rows_completed;
                    candidate.work.recipe_prefix_completed = progress.recipe_prefix_completed;
                    if advanced {
                        candidate.work.batch = None;
                    }
                }
            }
            CandidateAction::Retire => self.probes.candidate = None,
            CandidateAction::Promote => {
                let candidate = self.probes.candidate.take().expect("获准完整probe候选");
                candidate.work.current.version.completion.completed();
                candidate.work.current.version.dfg.completion.completed();
                self.dfg = Some(candidate.work.current.version.dfg.clone());
                self.probes.next_slot = (candidate.slot + 1) % 2;
            }
            CandidateAction::Install { slot, plan: new } => {
                let CreatedHdr {
                    version,
                    scratch,
                    asset,
                    parameters,
                } = self.create_hdr_resources(device, queue, *new);
                uploads.retain_resource(version.params.lease.clone());
                let bytes = bytemuck::bytes_of(&parameters);
                let receipt = uploads.write_probe_parameters(
                    encoder,
                    &version.params.buffer,
                    bytes,
                    &version.params.lease,
                );
                let total_recipes = scratch.plan.recipes.len();
                self.next_version = version.version_id.checked_add(1).expect("纯计划版本先验证");
                self.dfg = Some(version.dfg.clone());
                self.probes.candidate = Some(ProbeCandidate {
                    slot,
                    work: Candidate {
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
                        total_recipes,
                    },
                });
            }
        }
        if plan.retry_candidate_parameters {
            let candidate = &mut self
                .probes
                .candidate
                .as_mut()
                .expect("参数重录候选已固定")
                .work;
            uploads.retain_resource(candidate.current.version.params.lease.clone());
            candidate.parameter_receipt = uploads.write_probe_parameters(
                encoder,
                &candidate.current.version.params.buffer,
                bytemuck::bytes_of(&candidate.current.parameters),
                &candidate.current.version.params.lease,
            );
        }
        if let Some(batch) = plan.batch {
            let c = &mut self.probes.candidate.as_mut().expect("获准当批候选").work;
            let scratch = c.current.scratch.as_ref().expect("当批scratch");
            match batch.range {
                BatchRange::SourceRows { .. } => {
                    let rows = plan.rows.take().expect("源行已早验证");
                    uploads.retain_resource(scratch.panorama.lease.clone());
                    let receipt = uploads.write_probe_source_rows(
                        encoder,
                        &scratch.panorama.texture,
                        EnvironmentSourceRows {
                            full_extent: rows.full_extent,
                            origin_y: rows.origin_y,
                            row_count: rows.row_count,
                            data: &c.asset.rgba16f_le()[rows.source_range],
                        },
                        &scratch.panorama.lease,
                    );
                    c.batch = Some(PendingBatch::Source {
                        range: batch.range,
                        receipt,
                    });
                }
                BatchRange::Recipes { .. } => {
                    let token = CookBatchToken::default();
                    c.batch = Some(PendingBatch::Cook {
                        range: batch.range,
                        token: token.clone(),
                    });
                    self.probes.scheduled = Some(ProbeScheduled {
                        scratch: scratch.clone(),
                        version: c.current.version.clone(),
                        range: batch.range,
                        token,
                    });
                }
            }
        }
        self.probes.active = plan.active;
        if let Some(lease) = plan.packet_lease {
            if let Some(parameters) = &plan.parameters {
                self.commit_probe_packet(
                    device,
                    encoder,
                    uploads,
                    lease,
                    bytemuck::bytes_of(parameters),
                );
            } else {
                assert!(plan.shrink_parameters);
                self.commit_probe_packet(
                    device,
                    encoder,
                    uploads,
                    lease,
                    bytemuck::bytes_of(&plan.base_parameters),
                );
            }
        }
        self.probes.packet = plan.parameters;
    }
}
