//! 显示参数64B写时复制；旧宿主仍绑定原缓冲，不依赖被取消的同址覆盖。
use super::super::{allocation, budget::admit, cache::HdrVersion};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::{ResourceBudget, ResourceLease},
        uploads::{FrameUploads, ReplayableCopyReceipt},
    },
    production::EnvironmentParameters,
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

pub(in crate::canvas_wgpu::scene::environment) struct ParameterPlan {
    pub parameters: EnvironmentParameters,
    pub lease: Option<ResourceLease>,
}

impl ParameterPlan {
    pub(super) fn new(
        budget: &ResourceBudget,
        old: EnvironmentParameters,
        parameters: EnvironmentParameters,
        force: bool,
    ) -> Result<Self, CanvasRenderError> {
        let lease = if force || old != parameters {
            Some(admit(budget, &[64])?.pop().expect("64B参数票据"))
        } else {
            None
        };
        Ok(Self { parameters, lease })
    }
    pub(super) fn staging_bytes(&self) -> u64 {
        if self.lease.is_some() { 72 } else { 0 }
    }
}

pub(super) fn copy_parameters(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    uploads: &mut FrameUploads<'_>,
    parameters: &EnvironmentParameters,
    lease: ResourceLease,
) -> (
    super::super::EnvironmentBufferBinding,
    ReplayableCopyReceipt,
) {
    let binding = allocation::pending_params(device, lease);
    uploads.retain_resource(binding.lease.clone());
    let bytes: &[u8; 64] = bytemuck::bytes_of(parameters)
        .try_into()
        .expect("环境参数ABI固定64B");
    let receipt = uploads.write_environment_params(encoder, &binding.buffer, bytes);
    (binding, receipt)
}

/// 新版本只换真实参数binding；原纹理/采样器/DFG共享同allocation票据。
pub(in crate::canvas_wgpu::scene::environment) fn with_parameters(
    version: &Arc<HdrVersion>,
    params: super::super::EnvironmentBufferBinding,
) -> Arc<HdrVersion> {
    Arc::new(HdrVersion {
        binding_reuse: version.binding_reuse,
        diffuse_dispatch: version.diffuse_dispatch,
        version_id: version.version_id,
        source: version.source.clone(),
        layout: version.layout.clone(),
        source_cube: version.source_cube.clone(),
        diffuse: version.diffuse.clone(),
        prefilter: version.prefilter.clone(),
        params,
        dfg: version.dfg.clone(),
        sampler: version.sampler.clone(),
        completion: version.completion.clone(),
        encoded_cooks: AtomicU64::new(version.encoded_cooks.load(Ordering::Relaxed)),
        maximum_absolute_quantization_error: version.maximum_absolute_quantization_error,
        maximum_relative_quantization_error: version.maximum_relative_quantization_error,
    })
}
