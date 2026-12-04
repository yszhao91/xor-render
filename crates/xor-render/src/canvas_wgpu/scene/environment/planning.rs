//! 所有输入、Ready快照、完整工作量和预算先验证；拒绝没有GPU变更。
use super::{
    budget::upload_staging,
    layout::{EnvironmentLayout, capacity_overflow},
    plan::{
        EnvironmentFramePlan, EnvironmentPlanInputs, EnvironmentPlanningBase, NewHdrPlan,
        PlanAction,
    },
    recipes::RecipePlan,
    state::EnvironmentState,
    tickets::{BankTickets, HdrTickets},
    types::EnvironmentSourceIdentity,
};
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::CanvasRenderError,
    production::{EnvironmentParameters, RenderEnvironmentAsset},
};

fn parameters(input: &CanvasSceneEnvironment) -> Result<EnvironmentParameters, CanvasRenderError> {
    EnvironmentParameters::new(input, 8.0).map_err(|error| CanvasRenderError::InvalidEnvironment {
        reason: error.reason(),
    })
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn plan(
        &self,
        inputs: EnvironmentPlanInputs<'_>,
    ) -> Result<EnvironmentFramePlan, CanvasRenderError> {
        if self.update_policy == crate::production::EnvironmentUpdatePolicy::Bounded {
            return self.plan_bounded(inputs);
        }
        let rebuild = inputs.base == EnvironmentPlanningBase::AuthoritativeRebuild
            || self.authoritative_rebuild_required();
        if !inputs.has_renderable_views {
            return Ok(EnvironmentFramePlan::simple(
                PlanAction::NoRender {
                    rebuild_requested: rebuild,
                },
                0,
                0,
            ));
        }
        let params = parameters(inputs.input)?;
        if inputs.input.mode == EnvironmentMode::HdrIbl {
            self.capabilities.require_cook()?;
            let asset = self.selected_asset(&inputs)?;
            return self.plan_hdr(inputs, params, asset, rebuild);
        }
        if !self.capabilities.sampling_supported {
            return Ok(EnvironmentFramePlan::simple(
                PlanAction::Legacy {
                    mode: inputs.input.mode,
                },
                0,
                0,
            ));
        }
        let new_bank = self.bank.is_none();
        let replacement = rebuild && !new_bank;
        // HDR权威恢复只替换HDR参数；bank旧参数Copy可能已取消。
        // 返回fallback时重新写模式/旋转/强度，不能只凭bank CPU相等跳过。
        let copy_parameters = !new_bank
            && !replacement
            && (self.hdr.is_some()
                || self
                    .bank
                    .as_ref()
                    .is_some_and(|bank| bank.parameters != params));
        let (bank, replacement_params, new_capacity) =
            BankTickets::plan(&self.budget, new_bank, replacement)?;
        let version_id = if new_bank || replacement || self.hdr.is_some() {
            self.planned_version()?
        } else {
            self.version_id
        };
        Ok(EnvironmentFramePlan::simple(
            PlanAction::Fallback {
                bank,
                replacement_params,
                parameters: params,
                copy_parameters,
                version_id,
                mode: inputs.input.mode,
            },
            if copy_parameters { 72 } else { 0 },
            new_capacity,
        ))
    }

    pub(super) fn selected_asset<'a>(
        &self,
        inputs: &EnvironmentPlanInputs<'a>,
    ) -> Result<&'a RenderEnvironmentAsset, CanvasRenderError> {
        let key = inputs
            .input
            .asset_key
            .as_ref()
            .ok_or(CanvasRenderError::InvalidEnvironment {
                reason: "HDR模式缺少环境资产键",
            })?;
        let mut matches = inputs
            .assets
            .iter()
            .filter(|asset| asset.asset_key() == key);
        let asset = matches
            .next()
            .ok_or_else(|| CanvasRenderError::MissingEnvironmentAsset {
                namespace: key.namespace.clone(),
                key: key.key.clone(),
            })?;
        if matches.next().is_some() {
            return Err(CanvasRenderError::EnvironmentIdentityCollision);
        }
        self.validate_owned_source(asset)?;
        Ok(asset)
    }

    /// CPU目录变更不能绕过仍被实际active/candidate持有的同修订内容身份。
    pub(in crate::canvas_wgpu) fn validate_owned_source(
        &self,
        asset: &RenderEnvironmentAsset,
    ) -> Result<(), CanvasRenderError> {
        if let Some(current) = &self.hdr {
            if current.version.source.collides(asset) {
                return Err(CanvasRenderError::EnvironmentIdentityCollision);
            }
        }
        if let Some(candidate) = &self.stream.candidate {
            let old = &candidate.current.version.source;
            if old.collides(asset) {
                return Err(CanvasRenderError::EnvironmentIdentityCollision);
            }
        }
        // 全局与局部源共用目录：同key/revision不可替换仍被实际reader持有的内容。
        if self
            .probes
            .active
            .iter()
            .flatten()
            .any(|a| a.version.source.collides(asset))
            || self
                .probes
                .candidate
                .as_ref()
                .is_some_and(|c| c.work.current.version.source.collides(asset))
        {
            return Err(CanvasRenderError::EnvironmentIdentityCollision);
        }
        Ok(())
    }

    pub(super) fn planned_version(&self) -> Result<u64, CanvasRenderError> {
        self.next_version
            .checked_add(1)
            .ok_or_else(capacity_overflow)?;
        Ok(self.next_version)
    }

    fn plan_hdr(
        &self,
        inputs: EnvironmentPlanInputs<'_>,
        params: EnvironmentParameters,
        asset: &RenderEnvironmentAsset,
        rebuild: bool,
    ) -> Result<EnvironmentFramePlan, CanvasRenderError> {
        let identity = EnvironmentSourceIdentity::new(asset);
        if let Some(current) = self
            .hdr
            .as_ref()
            .filter(|current| !rebuild && current.version.source == identity)
        {
            let ready =
                current.version.completion.is_ready() && current.version.dfg.completion.is_ready();
            let scratch = if ready {
                None
            } else {
                Some(
                    current
                        .scratch
                        .as_ref()
                        .expect("未完成候选必须保留完整Cook来源")
                        .clone(),
                )
            };
            let copy_parameters = current.parameters != params;
            let recipe_count = scratch
                .as_ref()
                .map_or(0, |scratch| scratch.plan.recipes.len() as u32);
            let evaluation_count = scratch
                .as_ref()
                .map_or(0, |scratch| scratch.plan.evaluations);
            return Ok(EnvironmentFramePlan {
                staging_bytes: if copy_parameters { 72 } else { 0 },
                new_capacity_bytes: 0,
                recipe_count,
                evaluation_count,
                cook_required: !ready,
                action: PlanAction::ReuseHdr {
                    version: current.version.clone(),
                    scratch,
                    parameters: params,
                    copy_parameters,
                },
            });
        }
        let layout = EnvironmentLayout::new(
            &self.capabilities,
            [asset.width(), asset.height()],
            u64::try_from(asset.rgba16f_le().len()).map_err(|_| capacity_overflow())?,
        )?;
        let existing_dfg = self
            .dfg
            .as_ref()
            .filter(|dfg| !rebuild || dfg.completion.is_ready())
            .cloned();
        let dfg_required = existing_dfg
            .as_ref()
            .is_none_or(|dfg| !dfg.completion.is_ready());
        let recipes = RecipePlan::new_with_dispatch(
            &layout,
            &self.capabilities,
            dfg_required,
            self.max_evaluations,
            self.diffuse_dispatch,
        )?;
        let staging_bytes = upload_staging(
            layout.source_extent,
            inputs.max_chunk_bytes,
            &self.capabilities.limits,
        )?
        .checked_add(72)
        .ok_or_else(capacity_overflow)?;
        let version_id = self.planned_version()?;
        let initial_bank_parameters = parameters(&CanvasSceneEnvironment::default())?;
        let (tickets, new_capacity_bytes) = HdrTickets::plan(
            &self.budget,
            &layout,
            recipes.slab.bytes,
            self.bank.is_none(),
            existing_dfg.is_none(),
        )?;
        let recipe_count = u32::try_from(recipes.recipes.len()).map_err(|_| capacity_overflow())?;
        Ok(EnvironmentFramePlan {
            staging_bytes,
            new_capacity_bytes,
            evaluation_count: recipes.evaluations,
            recipe_count,
            cook_required: true,
            action: PlanAction::ReplaceHdr(Box::new(NewHdrPlan {
                asset: asset.clone(),
                layout,
                recipes,
                tickets,
                existing_dfg,
                parameters: params,
                initial_bank_parameters,
                version_id,
            })),
        })
    }
}
