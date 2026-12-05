//! 每个实际句柄克隆都携带同allocation凭证，不用裸id跨预算域比较。
use super::state::EnvironmentState;
use crate::{
    canvas_scene::EnvironmentMode,
    canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads},
};

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct EnvironmentTextureBinding {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub lease: ResourceLease,
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct EnvironmentBufferBinding {
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct EnvironmentBindingSnapshot {
    pub diffuse: EnvironmentTextureBinding,
    pub prefilter: EnvironmentTextureBinding,
    pub dfg: EnvironmentTextureBinding,
    pub params: EnvironmentBufferBinding,
    pub sampler: wgpu::Sampler,
    pub version_id: u64,
    pub mode: EnvironmentMode,
}

impl EnvironmentBindingSnapshot {
    /// group2真实帧读者；实际参数copy由提交路径单独升级为Copy票据。
    pub(in crate::canvas_wgpu) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        for lease in [
            &self.diffuse.lease,
            &self.prefilter.lease,
            &self.dfg.lease,
            &self.params.lease,
        ] {
            uploads.retain_frame_resource(lease.clone());
        }
    }

    /// 绑定依赖身份比较包含视图及凭证，避免bank的两个Cube槽重复收费。
    pub(in crate::canvas_wgpu) fn same_resources(&self, other: &Self) -> bool {
        self.mode == other.mode
            && self.version_id == other.version_id
            && self.diffuse.view == other.diffuse.view
            && self.prefilter.view == other.prefilter.view
            && self.dfg.view == other.dfg.view
            && self.diffuse.lease.same_allocation(&other.diffuse.lease)
            && self.prefilter.lease.same_allocation(&other.prefilter.lease)
            && self.dfg.lease.same_allocation(&other.dfg.lease)
            && self.params.lease.same_allocation(&other.params.lease)
    }
}

impl EnvironmentState {
    /// owned快照保证root的合并group2缓存与宿主旧编码都能保留对应凭证。
    pub(in crate::canvas_wgpu) fn binding_snapshot(&self) -> Option<EnvironmentBindingSnapshot> {
        if !self.capabilities.sampling_supported {
            return None;
        }
        if let Some(current) = &self.hdr {
            let version = &current.version;
            return Some(EnvironmentBindingSnapshot {
                diffuse: version.diffuse.clone(),
                prefilter: version.prefilter.clone(),
                dfg: version.dfg.binding.clone(),
                params: version.params.clone(),
                sampler: version.sampler.clone(),
                version_id: version.version_id,
                mode: self.mode,
            });
        }
        self.bank.as_ref().map(|bank| EnvironmentBindingSnapshot {
            diffuse: bank.black.clone(),
            prefilter: bank.black.clone(),
            dfg: bank.zero_dfg.clone(),
            params: bank.params.clone(),
            sampler: bank.sampler.clone(),
            version_id: self.version_id,
            mode: self.mode,
        })
    }
}
