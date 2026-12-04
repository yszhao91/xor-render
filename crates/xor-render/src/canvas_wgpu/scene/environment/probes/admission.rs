//! 全live环境票据一次准入；纹理数据仍由原已验证prepared source提供。
use super::super::{
    layout::EnvironmentLayout, plan::NewHdrPlan, recipes::RecipePlan, state::EnvironmentState,
    tickets::HdrTickets,
};
use crate::{
    canvas_scene::CanvasSceneEnvironment,
    canvas_wgpu::CanvasRenderError,
    production::{EnvironmentParameters, RenderEnvironmentAsset},
};

impl EnvironmentState {
    pub(super) fn admit_probe_source(
        &self,
        asset: &RenderEnvironmentAsset,
    ) -> Result<Option<(Box<NewHdrPlan>, u64)>, CanvasRenderError> {
        self.capabilities.require_cook()?;
        let existing_dfg = self
            .dfg
            .as_ref()
            .filter(|d| d.completion.is_ready())
            .cloned();
        let layout = EnvironmentLayout::new(
            &self.capabilities,
            [asset.width(), asset.height()],
            asset.rgba16f_le().len() as u64,
        )?;
        let recipes = RecipePlan::new_with_dispatch(
            &layout,
            &self.capabilities,
            existing_dfg.is_none(),
            self.max_evaluations,
            self.diffuse_dispatch,
        )?;
        let reserved = HdrTickets::plan(
            &self.budget,
            &layout,
            recipes.slab.bytes,
            false,
            existing_dfg.is_none(),
        );
        let (tickets, capacity) = match reserved {
            Ok(value) => value,
            // 候选无法与实际旧owner同驻留时排队保旧；不提额、不提前退款。
            Err(CanvasRenderError::GpuResourceBudgetExceeded { .. }) => return Ok(None),
            Err(error) => return Err(error),
        };
        let parameters = EnvironmentParameters::new(&CanvasSceneEnvironment::default(), 8.0)
            .expect("原默认环境参数合法");
        Ok(Some((
            Box::new(NewHdrPlan {
                asset: asset.clone(),
                layout,
                recipes,
                tickets,
                existing_dfg,
                parameters,
                initial_bank_parameters: parameters,
                version_id: self.planned_version()?,
            }),
            capacity,
        )))
    }
}
