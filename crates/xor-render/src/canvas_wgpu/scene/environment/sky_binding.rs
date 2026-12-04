//! 背景原Cube独立读者；不把无用source读混进表面IBL的group2。
use super::{EnvironmentBufferBinding, EnvironmentState, EnvironmentTextureBinding};
use crate::canvas_wgpu::uploads::FrameUploads;

#[derive(Clone)]
pub(in crate::canvas_wgpu) struct EnvironmentSkyBindingSnapshot {
    pub source: EnvironmentTextureBinding,
    pub params: EnvironmentBufferBinding,
    pub sampler: wgpu::Sampler,
}

impl EnvironmentSkyBindingSnapshot {
    pub(in crate::canvas_wgpu) fn same_resources(&self, other: &Self) -> bool {
        self.source.view == other.source.view
            && self.source.lease.same_allocation(&other.source.lease)
            && self.params.lease.same_allocation(&other.params.lease)
            && self.sampler == other.sampler
    }
    pub(in crate::canvas_wgpu) fn retain_read(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.source.lease.clone());
        uploads.retain_frame_resource(self.params.lease.clone());
    }
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn sky_binding_snapshot(
        &self,
    ) -> Option<EnvironmentSkyBindingSnapshot> {
        if !self.capabilities.sampling_supported {
            return None;
        }
        if let Some(current) = &self.hdr {
            let version = &current.version;
            return Some(EnvironmentSkyBindingSnapshot {
                source: version.source_cube.clone(),
                params: version.params.clone(),
                sampler: version.sampler.clone(),
            });
        }
        self.bank
            .as_ref()
            .map(|bank| EnvironmentSkyBindingSnapshot {
                source: bank.black.clone(),
                params: bank.params.clone(),
                sampler: bank.sampler.clone(),
            })
    }
}
