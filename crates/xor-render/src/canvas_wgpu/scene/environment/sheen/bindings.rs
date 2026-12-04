//! 主图只采与当前HDR source版本配对且完成的Charlie；未Ready借原黑/零真票据。
use super::super::{binding::EnvironmentTextureBinding, state::EnvironmentState};
use crate::{canvas_scene::EnvironmentMode, canvas_wgpu::uploads::FrameUploads};

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct SheenEnvironmentBindingSnapshot {
    pub cube: EnvironmentTextureBinding,
    pub energy: EnvironmentTextureBinding,
    pub source_version: u64,
    pub ready: bool,
}
impl SheenEnvironmentBindingSnapshot {
    pub(in crate::canvas_wgpu) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.cube.lease.clone());
        uploads.retain_frame_resource(self.energy.lease.clone());
    }
    pub(in crate::canvas_wgpu) fn same_resources(&self, other: &Self) -> bool {
        self.ready == other.ready
            && self.source_version == other.source_version
            && self.cube.view == other.cube.view
            && self.energy.view == other.energy.view
            && self.cube.lease.same_allocation(&other.cube.lease)
            && self.energy.lease.same_allocation(&other.energy.lease)
    }
}
impl EnvironmentState {
    /// 真实完成callback前继续要求可渲染帧；Preview也须完成独立E。
    pub(in crate::canvas_wgpu::scene::environment) fn sheen_update_pending(&self) -> bool {
        self.sheen.scene_draw_count > 0
            && (!self
                .sheen
                .energy
                .as_ref()
                .is_some_and(|e| e.completion.is_ready())
                || (self.mode == EnvironmentMode::HdrIbl
                    && self
                        .hdr
                        .as_ref()
                        .is_some_and(|hdr| hdr.version.completion.is_ready())
                    && !self.sheen_binding_snapshot().is_some_and(|s| s.ready)))
    }
    pub(in crate::canvas_wgpu) fn sheen_binding_snapshot(
        &self,
    ) -> Option<SheenEnvironmentBindingSnapshot> {
        if self.mode == EnvironmentMode::HdrIbl {
            if let (Some(hdr), Some(sheen)) = (&self.hdr, &self.sheen.current) {
                let v = &sheen.version;
                if hdr.version.completion.is_ready()
                    && v.completion.is_ready()
                    && v.energy.completion.is_ready()
                    && v.source_version == hdr.version.version_id
                    && v.source == hdr.version.source
                {
                    return Some(SheenEnvironmentBindingSnapshot {
                        cube: v.cube.clone(),
                        energy: v.energy.binding.clone(),
                        source_version: v.source_version,
                        ready: true,
                    });
                }
            }
        }
        self.bank.as_ref().map(|b| SheenEnvironmentBindingSnapshot {
            cube: b.black.clone(),
            energy: self
                .sheen
                .energy
                .as_ref()
                .filter(|e| e.completion.is_ready())
                .map_or_else(|| b.zero_dfg.clone(), |e| e.binding.clone()),
            source_version: 0,
            ready: false,
        })
    }
}
