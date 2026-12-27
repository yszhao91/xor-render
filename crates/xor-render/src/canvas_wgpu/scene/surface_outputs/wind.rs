//! Wind只增加实际输出/动态页使用的producer；复用同Resolve与身份/motion绑定。
use super::{
    programs::{producer_key, SurfaceProducerProgram},
    SurfaceOutputState,
};
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_wgpu::{
        scene::{
            material_programs::{AuthorSceneDemand, ProgramCapacityLease},
            ScenePipelines,
        },
        CanvasRenderError,
    },
};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct WindSurfaceStage {
    outputs: CanvasAuxiliaryOutputs,
    taa: bool,
    static_needed: bool,
    dynamic_needed: bool,
    previous: [Option<Arc<SurfaceProducerProgram>>; 2],
    authors: [Option<super::author::SurfaceAuthorDescriptor>; 2],
    capacities: [Option<ProgramCapacityLease>; 2],
    visible: bool,
    coverage: bool,
    winner: bool,
}
pub(in crate::canvas_wgpu::scene) struct WindSurfaceCandidate {
    index: usize,
    programs: [Option<Arc<SurfaceProducerProgram>>; 2],
}
impl SurfaceOutputState {
    #[expect(
        clippy::too_many_arguments,
        reason = "同一原Surface计划的固定资格与图需求"
    )]
    pub(in crate::canvas_wgpu::scene) fn stage_wind_surface(
        &self,
        device: &wgpu::Device,
        p: &ScenePipelines,
        outputs: CanvasAuxiliaryOutputs,
        taa: bool,
        needed: bool,
        dynamic: bool,
        d: &AuthorSceneDemand,
    ) -> Result<Option<WindSurfaceStage>, CanvasRenderError> {
        if !needed || outputs.is_empty() {
            return Ok(None);
        }
        // 原冷mesh已按真实Wind Surface资格收集；不能为无关静态作者再复制整套PSO。
        let wind_demand = d.wind_surface();
        let d = &wind_demand;
        super::super::wind::layout::validate(
            &device.limits(),
            2 + u32::from(outputs.motion_vectors) + u32::from(p.visible.is_some()),
        )?;
        let index = producer_key(outputs, taa);
        let previous: [Option<Arc<SurfaceProducerProgram>>; 2] = std::array::from_fn(|dynamic| {
            let i = index + 16 * dynamic;
            self.wind_author_producers[i]
                .as_ref()
                .or(self.wind_producers[i].as_ref())
                .cloned()
        });
        let missing = |dynamic: bool| {
            previous[usize::from(dynamic)]
                .as_ref()
                .is_none_or(|p| !p.matches_author(d))
        };
        let static_needed = missing(false);
        let dynamic_needed = dynamic && missing(true);
        if !static_needed && !dynamic_needed {
            return Ok(None);
        }
        Ok(Some(WindSurfaceStage {
            outputs,
            taa,
            static_needed,
            dynamic_needed,
            authors: [
                if static_needed {
                    super::author::SurfaceAuthorDescriptor::from_demand(
                        d,
                        p,
                        outputs,
                        taa,
                        false,
                        previous[0].clone(),
                    )?
                } else {
                    None
                },
                if dynamic_needed {
                    super::author::SurfaceAuthorDescriptor::from_demand(
                        d,
                        p,
                        outputs,
                        taa,
                        true,
                        previous[1].clone(),
                    )?
                } else {
                    None
                },
            ],
            previous,
            capacities: [None, None],
            visible: p.visible.is_some(),
            coverage: super::raster::coverage_enabled(p, outputs, taa),
            winner: super::raster::coverage_enabled(p, outputs, taa)
                && p.split
                    .as_ref()
                    .is_some_and(|s| s.filter_wind || s.compact_wind),
        }))
    }
    pub(in crate::canvas_wgpu::scene) fn publish_wind_surface(
        &mut self,
        c: Option<WindSurfaceCandidate>,
    ) {
        if let Some(c) = c {
            for (dynamic, p) in c.programs.into_iter().enumerate() {
                if let Some(p) = p {
                    let i = c.index + 16 * dynamic;
                    if p.has_author() {
                        if self.wind_producers[i].is_none() {
                            self.wind_producers[i] = Some(p.builtin());
                        }
                        self.wind_author_producers[i] = Some(p);
                    } else {
                        self.wind_author_producers[i] = None;
                        self.wind_producers[i] = Some(p);
                    }
                }
            }
        }
    }
    pub(super) fn wind_program(
        &self,
        outputs: CanvasAuxiliaryOutputs,
        taa: bool,
        dynamic: bool,
    ) -> &SurfaceProducerProgram {
        let i = producer_key(outputs, taa) + 16 * usize::from(dynamic);
        self.wind_author_producers[i]
            .as_ref()
            .or(self.wind_producers[i].as_ref())
            .expect("实际Wind共享输出PSO已联合准入")
    }
    pub(in crate::canvas_wgpu::scene) fn wind_builtin_count(&self) -> u32 {
        self.wind_producers
            .iter()
            .flatten()
            .map(|p| p.pipeline_count())
            .sum()
    }
}
impl WindSurfaceStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        let authors = self.author_counts();
        [self.static_needed, self.dynamic_needed]
            .into_iter()
            .enumerate()
            .map(|(i, needed)| {
                u32::from(needed)
                    * (u32::from(self.previous[i].is_none())
                        * (4 + 4 * u32::from(self.visible))
                        * (1 + u32::from(self.coverage) + u32::from(self.winner))
                        + authors[i])
            })
            .sum()
    }
    pub(in crate::canvas_wgpu::scene) fn author_counts(&self) -> [u32; 2] {
        std::array::from_fn(|i| {
            u32::from(if i == 0 {
                self.static_needed
            } else {
                self.dynamic_needed
            }) * (1 + u32::from(self.visible))
                * self.authors[i].as_ref().map_or(0, |a| a.multiplier())
        })
    }
    pub(in crate::canvas_wgpu::scene) fn with_capacities(
        mut self,
        c: [Option<ProgramCapacityLease>; 2],
    ) -> Self {
        self.capacities = c;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> Result<WindSurfaceCandidate, CanvasRenderError> {
        let mut authors = self.authors;
        let mut capacities = self.capacities;
        let mut previous = self.previous;
        let mut programs = [None, None];
        for (dynamic, program) in programs.iter_mut().enumerate() {
            if !(if dynamic == 0 {
                self.static_needed
            } else {
                self.dynamic_needed
            }) {
                continue;
            }
            let author =
                authors[dynamic]
                    .take()
                    .map(|descriptor| super::author::SurfaceAuthorInput {
                        descriptor,
                        capacity: capacities[dynamic].take(),
                    });
            if author.is_none() {
                if let Some(p) = previous[dynamic].take() {
                    *program = Some(p.builtin());
                    continue;
                }
            }
            *program = Some(Arc::new(super::raster::create_author_with_wind(
                device,
                p,
                self.outputs,
                self.taa,
                None,
                dynamic != 0,
                author,
                true,
            )?));
        }
        Ok(WindSurfaceCandidate {
            index: producer_key(self.outputs, self.taa),
            programs,
        })
    }
}
