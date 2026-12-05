//! 同Renderer唯一局部影owner；NoRender保旧资源但下一Render重核目录。
use super::super::{
    shadow_casters::{CasterProgram, GpuShadowCasters},
    visibility::IndirectIndexMode,
};
use super::{
    owner::{LocalShadowLightingSnapshot, LocalShadowOwner},
    program::{LocalShadowProgram, LocalShadowProgramStage},
    types::*,
};
use std::sync::Arc;
#[derive(Default)]
pub(in crate::canvas_wgpu) struct LocalShadowState {
    pub(super) geometry: LocalShadowGeometryRef,
    pub(super) graph: Arc<crate::production::LocalShadowGraphLayout>,
    pub(super) owner: Option<Arc<LocalShadowOwner>>,
    pub(super) program: Option<LocalShadowProgram>,
    pub(super) casters: Option<GpuShadowCasters>,
    pub(super) geometry_dirty: bool,
    pub(super) active: bool,
}
impl LocalShadowState {
    pub(in crate::canvas_wgpu::scene) fn raster_layout(&self) -> Option<&wgpu::BindGroupLayout> {
        self.program.as_ref().map(LocalShadowProgram::raster_layout)
    }
    /// 仅汇总已创建族；共享方向Compute时本地只收费十二个Raster。
    pub(in crate::canvas_wgpu::scene) fn prepared_pipeline_count(&self) -> u32 {
        self.program.as_ref().map_or(0, |p| p.pipeline_count)
    }
    /// 暖帧不创建程序；候选只由Root同线程错误Scope中的prepare构建。
    pub(in crate::canvas_wgpu::scene) fn stage_programs(
        &self,
        required: bool,
        gpu_casters: bool,
        index_mode: IndirectIndexMode,
        shared: Option<&Arc<CasterProgram>>,
    ) -> Option<LocalShadowProgramStage> {
        (required && self.program.is_none()).then(|| LocalShadowProgramStage {
            gpu_casters,
            index_mode,
            shared: shared.cloned(),
        })
    }
    pub(in crate::canvas_wgpu::scene) fn publish_programs(
        &mut self,
        prepared: Option<LocalShadowProgram>,
    ) {
        if let Some(p) = prepared {
            self.program = Some(p);
        }
    }
    pub(in crate::canvas_wgpu::scene) fn lighting_snapshot(
        &self,
    ) -> Option<LocalShadowLightingSnapshot> {
        self.active
            .then(|| {
                self.owner
                    .as_ref()
                    .map(|o| LocalShadowLightingSnapshot::new(Arc::clone(o)))
            })
            .flatten()
    }
    pub(in crate::canvas_wgpu) fn diagnostics(&self) -> crate::production::LocalShadowDiagnostics {
        let mut d = self.geometry.diagnostics;
        d.active = self.active;
        if let Some(o) = &self.owner {
            debug_assert_eq!(o.texture.width(), o.resolution);
            debug_assert_eq!(o.texture.depth_or_array_layers(), o.face_count);
        }
        d.current_target_bytes = self
            .owner
            .as_ref()
            .map_or(0, |o| o.leases.iter().map(|l| l.bytes()).sum());
        d.current_caster_bytes = self
            .casters
            .as_ref()
            .map_or(0, GpuShadowCasters::capacity_bytes);
        d
    }
}
