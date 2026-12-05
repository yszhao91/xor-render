//! 纯冷需求投影；先求源和真实缺槽数量，再与原作者容量票据一起准备。
use super::*;
use crate::canvas_wgpu::{
    scene::{
        environment::EnvironmentPipelineFlavor,
        material_programs::{mask_source, program_has_mask, ProgramCapacityLease},
        pipeline::{self, ScenePipelines},
    },
    CanvasRenderError,
};
impl AuthorPrograms {
    pub(in crate::canvas_wgpu::scene::pipeline::author) fn stage_shadows(
        &self,
        device: &wgpu::Device,
        p: &ScenePipelines,
        demand: &AuthorSceneDemand,
        routes: AuthorShadowDemand,
    ) -> Result<Option<ShadowStage>, CanvasRenderError> {
        if demand.directory.is_none()
            && self.mask_programs.is_empty()
            && self.shadow_variants.is_empty()
        {
            return Ok(None);
        }
        let snapshot = (demand.shadow_snapshot(), routes);
        if self.shadow_snapshot == Some(snapshot) {
            return Ok(None);
        }
        let mut stage = ShadowStage {
            pending: Vec::new(),
            masks: BTreeSet::new(),
            count: 0,
            snapshot,
        };
        let mut missing: BTreeMap<ShadowKey, (Arc<CompiledMaterialProgram>, BTreeSet<ShadowKey>)> =
            BTreeMap::new();
        for (program, raster_mask, wind) in demand.shadow_programs() {
            if !program_has_mask(program) {
                continue;
            }
            stage.masks.insert(program.digest());
            for (local, visible, active) in [
                (false, false, routes.directional),
                (false, true, routes.directional_visible),
                (true, false, routes.local),
                (true, true, routes.local_visible),
            ] {
                if !active {
                    continue;
                }
                for raster in 0..4 {
                    if raster_mask & (1 << raster) == 0 {
                        continue;
                    }
                    let key = ShadowKey {
                        program: program.digest(),
                        local,
                        visible,
                        wind,
                        raster: if raster >= 2 { 2 } else { raster },
                    };
                    if self.shadow_variants.contains_key(&key) {
                        continue;
                    }
                    let group = ShadowKey {
                        visible: false,
                        raster: 0,
                        ..key
                    };
                    missing
                        .entry(group)
                        .or_insert_with(|| (program.clone(), BTreeSet::new()))
                        .1
                        .insert(key);
                }
            }
        }
        for (group, (program, missing)) in missing {
            let host = if group.local {
                crate::canvas_wgpu::scene::local_shadows::shader::source(
                    p.storage_instances,
                    p.material_quality,
                )
            } else {
                pipeline::shader_source_with_material_quality(
                    p.storage_instances,
                    p.environment_flavor != EnvironmentPipelineFlavor::LegacyModes,
                    p.shadow_cascades,
                    p.material_quality,
                )
            };
            let host = if group.wind {
                crate::canvas_wgpu::scene::wind::shader::compose(host)
            } else {
                host
            };
            let source = mask_source(&program, host)?.map_host(|host| {
                crate::canvas_wgpu::scene::alpha_coverage::source::finalize(device, &host)
            });
            stage.count = stage.count.checked_add(missing.len() as u32).ok_or(
                CanvasRenderError::ProgramPreparationFailed {
                    stage: "author shadow raster",
                    reason: "作者阴影缺槽数量溢出".into(),
                },
            )?;
            stage.pending.push(PendingShadow {
                program,
                source,
                missing: missing.into_iter().collect(),
            });
        }
        Ok(Some(stage))
    }
}
impl ShadowStage {
    pub(in crate::canvas_wgpu::scene::pipeline::author) fn count(&self) -> u32 {
        self.count
    }
    pub(in crate::canvas_wgpu::scene::pipeline::author) fn prepare(
        self,
        device: &wgpu::Device,
        p: &ScenePipelines,
        local_raster: Option<&wgpu::BindGroupLayout>,
        capacity: &mut Option<ProgramCapacityLease>,
    ) -> Result<ShadowCandidate, CanvasRenderError> {
        let mut variants = BTreeMap::new();
        for pending in self.pending {
            variants.extend(factory::prepare(
                device,
                p,
                pending,
                local_raster,
                capacity,
            )?);
        }
        Ok(ShadowCandidate {
            variants,
            masks: self.masks,
            snapshot: self.snapshot,
        })
    }
}
