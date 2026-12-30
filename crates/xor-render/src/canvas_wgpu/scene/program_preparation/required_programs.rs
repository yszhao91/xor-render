//! 原必须程序临时候选的轻装配；Visible与Direct同批checked、同一最终身份发布。
use super::{
    super::{pipeline::raster::SurfacePipelines, pipeline::ScenePipelines, SceneRenderer},
    budget::{DirectReceipt, RequiredReceipt},
    required_direct::RequiredDirectStage,
    required_surface::RequiredSurfaceStage,
    SceneProgramDemand,
};
use crate::canvas_wgpu::CanvasRenderError;

#[derive(Default)]
pub(super) struct RequiredPrograms {
    surface: Option<SurfacePipelines>,
    direct: Option<SurfacePipelines>,
    pub(super) receipt: RequiredProgramReceipt,
}

#[derive(Default)]
pub(super) struct RequiredProgramReceipt {
    visible: RequiredReceipt,
    direct: DirectReceipt,
}

pub(super) struct RequiredProgramStage {
    visible: Option<RequiredSurfaceStage>,
    direct: Option<RequiredDirectStage>,
}

/// 并发工厂只借用只读 GPU 句柄，不把带有阴影光栅缓存的整个 ScenePipelines 发到工作线程。
pub(super) struct RequiredInputs<'a> {
    pub(super) surface: &'a SurfacePipelines,
    pub(super) visible: Option<&'a super::super::visibility::raster::VisiblePipelines>,
    pub(super) shader: &'a wgpu::ShaderModule,
    pub(super) scene_layout: &'a wgpu::PipelineLayout,
    pub(super) samples: u32,
    pub(super) legacy: bool,
}

impl<'a> From<&'a ScenePipelines> for RequiredInputs<'a> {
    fn from(scene: &'a ScenePipelines) -> Self {
        Self {
            surface: &scene.surface,
            visible: scene.visible.as_ref(),
            shader: &scene.shader,
            scene_layout: &scene.scene_layout,
            samples: scene.surface_sample_count(),
            legacy: scene.environment_flavor
                == super::super::environment::EnvironmentPipelineFlavor::LegacyModes,
        }
    }
}

impl RequiredProgramStage {
    pub(super) fn is_empty(&self) -> bool {
        self.visible.is_none() && self.direct.is_none()
    }

    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        scene: &RequiredInputs<'_>,
    ) -> RequiredPrograms {
        RequiredPrograms {
            surface: self
                .visible
                .as_mut()
                .map(|stage| stage.prepare(device, scene)),
            direct: self
                .direct
                .as_mut()
                .map(|stage| stage.prepare(device, scene)),
            receipt: Default::default(),
        }
    }
}

impl SceneRenderer {
    pub(super) fn stage_required_programs(
        &self,
        demand: &SceneProgramDemand,
    ) -> Result<RequiredProgramStage, CanvasRenderError> {
        Ok(RequiredProgramStage {
            visible: self.stage_required_visible_surface(
                demand.required_visible_surface,
                demand.main_layers.visible_surface_mask(),
            )?,
            direct: self.stage_required_direct_surface(
                demand
                    .main_layers
                    .required_direct_mask(demand.required_visible_surface),
            )?,
        })
    }

    pub(super) fn observe_required_programs(
        &mut self,
        stage: &RequiredProgramStage,
        failed: bool,
    ) -> RequiredProgramReceipt {
        RequiredProgramReceipt {
            visible: self.observe_required_visible_surface(stage.visible.as_ref(), failed),
            direct: self.observe_required_direct_surface(stage.direct.as_ref(), failed),
        }
    }

    pub(super) fn publish_required_programs(
        &mut self,
        programs: RequiredPrograms,
    ) -> RequiredProgramReceipt {
        self.publish_required_visible_surface(programs.surface);
        if let Some(direct) = programs.direct {
            self.pipelines.surface.publish_missing(direct);
        }
        programs.receipt
    }

    pub(super) fn snapshot_required_programs(&mut self, receipt: RequiredProgramReceipt) {
        self.snapshot_required_visible_surface(receipt.visible);
        self.snapshot_required_direct_surface(receipt.direct);
    }
}

#[cfg(test)]
mod tests;
