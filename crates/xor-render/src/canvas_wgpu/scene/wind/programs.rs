//! 固定解析风的工具程序按实际需求迟建；原64程序额度不提高。
mod preparation;
use crate::canvas_wgpu::{
    scene::{pipeline::raster::ShadowPipelines, ScenePipelines},
    CanvasRenderError,
};
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::canvas_wgpu) struct WindProgramDemand {
    pub active: bool,
    pub directional: bool,
    pub directional_visible: bool,
    pub local: bool,
    pub local_visible: bool,
    pub edges: bool,
}
#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct WindShadowFamily {
    pub regular: [ShadowPipelines; 2],
    pub packed: Option<ShadowPipelines>,
}
#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct WindPrograms {
    pub layout: wgpu::BindGroupLayout,
    pub shadow: Option<WindShadowFamily>,
    pub visible_shadow: Option<WindShadowFamily>,
    pub local: Option<WindShadowFamily>,
    pub visible_local: Option<WindShadowFamily>,
    pub edges: Option<[wgpu::RenderPipeline; 2]>,
    pub visible_edges: Option<[wgpu::RenderPipeline; 2]>,
}
pub(in crate::canvas_wgpu::scene) struct WindProgramStage {
    demand: WindProgramDemand,
    packed: bool,
    visible: bool,
}
impl WindProgramStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        (6 + 3 * u32::from(self.packed))
            * (u32::from(self.demand.directional)
                + u32::from(self.demand.directional_visible)
                + u32::from(self.demand.local)
                + u32::from(self.demand.local_visible))
            + u32::from(self.demand.edges) * (2 + 2 * u32::from(self.visible))
    }
}
impl WindPrograms {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        [
            &self.shadow,
            &self.visible_shadow,
            &self.local,
            &self.visible_local,
        ]
        .into_iter()
        .flatten()
        .map(|f| 6 + 3 * u32::from(f.packed.is_some()))
        .sum::<u32>()
            + 2 * (u32::from(self.edges.is_some()) + u32::from(self.visible_edges.is_some()))
    }
}
impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn stage_wind(
        &self,
        device: &wgpu::Device,
        d: WindProgramDemand,
    ) -> Result<Option<WindProgramStage>, CanvasRenderError> {
        if !d.active {
            return Ok(None);
        }
        let required =
            2 + if self.shadow_cascades && (d.directional || d.directional_visible) {
                2
            } else {
                0
            } + u32::from(d.directional_visible || d.local_visible);
        super::layout::validate(&device.limits(), required)?;
        let old = self.wind.as_ref();
        let demand = WindProgramDemand {
            active: true,
            directional: d.directional && old.is_none_or(|p| p.shadow.is_none()),
            directional_visible: d.directional_visible
                && old.is_none_or(|p| p.visible_shadow.is_none()),
            local: d.local && old.is_none_or(|p| p.local.is_none()),
            local_visible: d.local_visible && old.is_none_or(|p| p.visible_local.is_none()),
            edges: d.edges && old.is_none_or(|p| p.edges.is_none()),
        };
        let stage = WindProgramStage {
            demand,
            packed: self.split.as_ref().is_some_and(|p| p.packed),
            visible: self.visible.is_some(),
        };
        Ok((old.is_none() || stage.pipeline_count() > 0).then_some(stage))
    }
    pub(in crate::canvas_wgpu::scene) fn publish_wind(&mut self, new: Option<WindPrograms>) {
        let Some(new) = new else {
            return;
        };
        if let Some(old) = self.wind.as_mut() {
            if new.shadow.is_some() {
                old.shadow = new.shadow;
            }
            if new.visible_shadow.is_some() {
                old.visible_shadow = new.visible_shadow;
            }
            if new.local.is_some() {
                old.local = new.local;
            }
            if new.visible_local.is_some() {
                old.visible_local = new.visible_local;
            }
            if new.edges.is_some() {
                old.edges = new.edges;
            }
            if new.visible_edges.is_some() {
                old.visible_edges = new.visible_edges;
            }
        } else {
            self.wind = Some(new);
        }
    }
    pub(in crate::canvas_wgpu::scene) fn wind_uniform_layout(
        &self,
    ) -> Option<&wgpu::BindGroupLayout> {
        self.wind.as_ref().map(|p| &p.layout)
    }
    pub(in crate::canvas_wgpu::scene) fn wind_pipeline_count(&self) -> u32 {
        self.wind.as_ref().map_or(0, WindPrograms::pipeline_count)
    }
}
