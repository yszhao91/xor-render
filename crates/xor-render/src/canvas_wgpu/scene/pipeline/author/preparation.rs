//! 同粗program/family仅发射一次；缺槽/角色先联合准入，再调用原单槽工厂。
use super::*;
use crate::canvas_wgpu::{
    scene::material_programs::{
        generate_controlled_one, generate_one, ProgramCapacityLease, ProgramConsumer,
    },
    CanvasRenderError,
};
impl super::super::ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn stage_author_programs(
        &self,
        device: &wgpu::Device,
        demand: AuthorSceneDemand,
        shadow_routes: AuthorShadowDemand,
    ) -> Result<Option<AuthorStage>, CanvasRenderError> {
        if !demand.active {
            return Ok(None);
        }
        let mut pending = BTreeMap::new();
        let mut count = 0u32;
        let legacy =
            self.environment_flavor == super::super::EnvironmentPipelineFlavor::LegacyModes;
        for (group, program, mask, blend) in demand.programs() {
            let mut missing = Vec::new();
            for (role, mask) in [
                (AuthorRasterRole::Direct, mask),
                (
                    AuthorRasterRole::Visible,
                    if self.visible.is_some() && group.family & 4 == 0 {
                        mask
                    } else {
                        0
                    },
                ),
                (AuthorRasterRole::Transparent, blend),
            ] {
                for raster in 0..4 {
                    let key = AuthorVariantKey {
                        raster,
                        role,
                        ..group
                    };
                    if mask & (1 << raster) != 0
                        && !self.author_programs.variants.contains_key(&key)
                    {
                        missing.push(key);
                    }
                }
            }
            if missing.is_empty() {
                continue;
            }
            let resource_key = factory::resource_key(group.family, program);
            if group.controlled {
                self.validate_controlled_main_layer_limits(&device.limits(), resource_key)?;
            } else {
                self.validate_author_main_layer_limits(
                    &device.limits(),
                    group.family,
                    resource_key,
                )?;
            }
            let patch = if group.controlled {
                generate_controlled_one(
                    program,
                    ProgramConsumer::Main,
                    factory::available_slots(resource_key),
                )?
            } else {
                generate_one(
                    program,
                    ProgramConsumer::Main,
                    factory::available_slots(resource_key),
                )?
            };
            let handles = (missing.len() as u32).checked_mul(if legacy { 2 } else { 1 });
            count = handles.and_then(|n| count.checked_add(n)).ok_or(
                CanvasRenderError::ProgramPreparationFailed {
                    stage: "author raster",
                    reason: "作者栅格缺项数量溢出".into(),
                },
            )?;
            pending.insert(
                group,
                PendingFamily {
                    program: program.clone(),
                    patch,
                    missing,
                },
            );
        }
        let shadow = self
            .author_programs
            .stage_shadows(device, self, &demand, shadow_routes)?;
        count = count
            .checked_add(shadow.as_ref().map_or(0, |s| s.count()))
            .ok_or(CanvasRenderError::ProgramPreparationFailed {
                stage: "author raster",
                reason: "作者主图/阴影联合缺槽数量溢出".into(),
            })?;
        let changed = shadow.is_some()
            || self.author_programs.catalog_digest != demand.directory.as_ref().map(|d| d.digest());
        Ok((changed || !pending.is_empty()).then_some(AuthorStage {
            demand,
            pending,
            count,
            shadow,
        }))
    }
}
impl AuthorStage {
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        p: &super::super::ScenePipelines,
        mut capacity: Option<ProgramCapacityLease>,
        local_raster: Option<&wgpu::BindGroupLayout>,
    ) -> Result<AuthorCandidate, CanvasRenderError> {
        let mut variants = BTreeMap::new();
        for (group, pending) in self.pending {
            for (key, family) in factory::prepare(
                device,
                p,
                &pending.program,
                group,
                pending.patch,
                &pending.missing,
            )? {
                let handles = family.handles();
                let lease = capacity
                    .as_mut()
                    .expect("缺项实际句柄先预付")
                    .split(handles.len() as u32);
                let owner = AuthorProgramOwner::new(pending.program.clone(), handles, lease);
                variants.insert(key, family.publish(owner));
            }
        }
        let shadow = self
            .shadow
            .map(|s| s.prepare(device, p, local_raster, &mut capacity))
            .transpose()?;
        assert!(
            capacity.as_ref().is_none_or(|c| c.count() == 0),
            "栅格缺项按实际句柄核销"
        );
        Ok(AuthorCandidate {
            directory: self.demand.directory,
            variants,
            shadow,
        })
    }
}
