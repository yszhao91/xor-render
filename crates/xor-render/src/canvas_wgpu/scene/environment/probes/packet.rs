//! 全部两row与原global前缀同一次COW写，避免旧编码看到混合版本。
use super::super::{
    binding::EnvironmentBufferBinding,
    plan::{EnvironmentFramePlan, PlanAction},
    state::EnvironmentState,
};
use crate::{
    canvas_scene::CanvasSceneEnvironment,
    canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads},
    production::EnvironmentParameters,
};

pub(super) fn future_parameters(
    state: &EnvironmentState,
    plan: &EnvironmentFramePlan,
) -> EnvironmentParameters {
    match &plan.action {
        PlanAction::Fallback { parameters, .. } | PlanAction::ReuseHdr { parameters, .. } => {
            *parameters
        }
        PlanAction::ReplaceHdr(p) => p.parameters,
        PlanAction::Bounded(p) => p.parameters.parameters,
        _ => state
            .hdr
            .as_ref()
            .map(|h| h.parameters)
            .or_else(|| state.bank.as_ref().map(|b| b.parameters))
            .unwrap_or_else(|| {
                EnvironmentParameters::new(&CanvasSceneEnvironment::default(), 8.0)
                    .expect("默认环境参数合法")
            }),
    }
}
pub(super) fn parent_replaces_parameters(plan: &EnvironmentFramePlan) -> bool {
    match &plan.action {
        PlanAction::Fallback {
            bank,
            replacement_params,
            ..
        } => bank.is_some() || replacement_params.is_some(),
        PlanAction::ReplaceHdr(_) => true,
        PlanAction::Bounded(p) => {
            p.bank.is_some()
                || p.parameters.lease.is_some()
                || matches!(p.action, super::super::streaming::CandidateAction::Promote)
        }
        _ => false,
    }
}
impl EnvironmentState {
    pub(super) fn commit_probe_packet(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        lease: ResourceLease,
        data: &[u8],
    ) {
        assert_eq!(lease.bytes(), data.len() as u64);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor shared global/probe environment parameters"),
            size: lease.bytes(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        uploads.retain_resource(lease.clone());
        let receipt = uploads.write_probe_parameters(encoder, &buffer, data, &lease);
        let binding = EnvironmentBufferBinding { buffer, lease };
        if let Some(current) = &mut self.hdr {
            current.version =
                super::super::streaming::parameters::with_parameters(&current.version, binding);
        } else {
            self.bank
                .as_mut()
                .expect("原environment计划先创建fallback bank")
                .params = binding;
        }
        self.probes.packet_receipt = Some(receipt);
    }
}
