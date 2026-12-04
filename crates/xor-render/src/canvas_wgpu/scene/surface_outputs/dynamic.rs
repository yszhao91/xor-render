//! 动态Motion独立location14，静态族/材质/Scene ABI完全沿旧布局。
use super::{
    programs::{producer_key, SurfaceProducerProgram},
    SurfaceOutputState,
};
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_wgpu::{scene::ScenePipelines, CanvasRenderError},
};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct DynamicSurfaceStage {
    outputs: CanvasAuxiliaryOutputs,
    taa: bool,
    author: Option<super::author::SurfaceAuthorDescriptor>,
    previous: Option<Arc<SurfaceProducerProgram>>,
    author_capacity: Option<super::super::material_programs::ProgramCapacityLease>,
}
pub(in crate::canvas_wgpu::scene) struct DynamicSurfaceProgram {
    key: usize,
    program: Arc<SurfaceProducerProgram>,
}
impl SurfaceOutputState {
    pub(in crate::canvas_wgpu::scene) fn dynamic_requested_count(
        &self,
        outputs: CanvasAuxiliaryOutputs,
        taa: bool,
        needed: bool,
        visible: bool,
    ) -> u32 {
        if !needed
            || self.dynamic_producers[producer_key(outputs, taa)].is_some()
            || self.author_dynamic_producers[producer_key(outputs, taa)].is_some()
        {
            0
        } else {
            4 + u32::from(visible) * 4
        }
    }
    pub(in crate::canvas_wgpu::scene) fn stage_dynamic_surface_author(
        &self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
        outputs: CanvasAuxiliaryOutputs,
        taa: bool,
        needed: bool,
        d: &super::super::material_programs::AuthorSceneDemand,
    ) -> Result<Option<DynamicSurfaceStage>, CanvasRenderError> {
        let index = producer_key(outputs, taa);
        let previous = self.author_dynamic_producers[index]
            .as_ref()
            .or(self.dynamic_producers[index].as_ref())
            .cloned();
        if !needed || previous.as_ref().is_some_and(|p| p.matches_author(d)) {
            return Ok(None);
        }
        super::super::skinning::budget::validate(
            &device.limits(),
            true,
            pipelines.storage_instances,
            outputs.object_id,
        )?;
        super::motion_limits::validate(device, pipelines, outputs)?;
        super::temporal_limits::validate(&device.limits(), outputs, taa)?;
        Ok(Some(DynamicSurfaceStage {
            outputs,
            taa,
            author: super::author::SurfaceAuthorDescriptor::from_demand(
                d,
                pipelines,
                outputs,
                taa,
                true,
                previous.clone(),
            )?,
            previous,
            author_capacity: None,
        }))
    }
    pub(in crate::canvas_wgpu::scene) fn publish_dynamic_surface(
        &mut self,
        p: DynamicSurfaceProgram,
    ) {
        if p.program.has_author() {
            if self.dynamic_producers[p.key].is_none() {
                self.dynamic_producers[p.key] = Some(p.program.builtin());
            }
            self.author_dynamic_producers[p.key] = Some(p.program);
        } else {
            self.author_dynamic_producers[p.key] = None;
            self.dynamic_producers[p.key] = Some(p.program);
        }
    }
    pub(super) fn dynamic_program(
        &self,
        outputs: CanvasAuxiliaryOutputs,
        taa: bool,
    ) -> &SurfaceProducerProgram {
        self.author_dynamic_producers[producer_key(outputs, taa)]
            .as_ref()
            .or(self.dynamic_producers[producer_key(outputs, taa)].as_ref())
            .expect("动态Motion实际PSO应在联合提交前获准")
    }
}
impl DynamicSurfaceStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self, p: &ScenePipelines) -> u32 {
        u32::from(self.previous.is_none()) * (4 + 4 * u32::from(p.visible.is_some()))
            + self.author_pipeline_count(p)
    }
    pub(in crate::canvas_wgpu::scene) fn author_pipeline_count(&self, p: &ScenePipelines) -> u32 {
        (1 + u32::from(p.visible.is_some())) * self.author.as_ref().map_or(0, |a| a.multiplier())
    }
    pub(in crate::canvas_wgpu::scene) fn with_author_capacity(
        mut self,
        c: Option<super::super::material_programs::ProgramCapacityLease>,
    ) -> Self {
        self.author_capacity = c;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
    ) -> Result<DynamicSurfaceProgram, CanvasRenderError> {
        let program = match self.previous.filter(|_| self.author.is_none()) {
            Some(previous) => previous.builtin(),
            None => Arc::new(super::raster::create_author(
                device,
                pipelines,
                self.outputs,
                self.taa,
                None,
                true,
                self.author
                    .map(|descriptor| super::author::SurfaceAuthorInput {
                        descriptor,
                        capacity: self.author_capacity,
                    }),
            )?),
        };
        Ok(DynamicSurfaceProgram {
            key: producer_key(self.outputs, self.taa),
            program,
        })
    }
}
