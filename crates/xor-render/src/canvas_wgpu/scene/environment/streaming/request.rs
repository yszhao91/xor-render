//! 延期C只缓存已验证CPU布局/recipe；不创建C GPU或保存共享DFG GPU强引用。
use super::super::{
    dispatch::DiffuseDispatch,
    layout::{EnvironmentLayout, capacity_overflow},
    recipes::RecipePlan,
    state::EnvironmentState,
    types::EnvironmentSourceIdentity,
};
use super::types::TOTAL_EVALUATION_QUOTA;
use crate::{canvas_wgpu::CanvasRenderError, production::RenderEnvironmentAsset};
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene::environment) struct RequestDescriptor {
    pub identity: EnvironmentSourceIdentity,
    pub device_epoch: u64,
    pub limits: wgpu::Limits,
    pub dispatch: DiffuseDispatch,
    pub maximum_evaluations: u64,
    pub dfg_required: bool,
    pub layout: EnvironmentLayout,
    pub recipes: RecipePlan,
}

impl EnvironmentState {
    pub(super) fn request_descriptor(
        &self,
        asset: &RenderEnvironmentAsset,
        dfg_required: bool,
    ) -> Result<Arc<RequestDescriptor>, CanvasRenderError> {
        let identity = EnvironmentSourceIdentity::new(asset);
        let maximum_evaluations = self.max_evaluations.min(TOTAL_EVALUATION_QUOTA);
        if let Some(cached) = &self.stream.request_cache {
            if cached.identity == identity
                && cached.device_epoch == self.stream.device_epoch
                && cached.limits == self.capabilities.limits
                && cached.dispatch == self.diffuse_dispatch
                && cached.maximum_evaluations == maximum_evaluations
                && cached.dfg_required == dfg_required
            {
                return Ok(cached.clone());
            }
        }
        let layout = EnvironmentLayout::new(
            &self.capabilities,
            [asset.width(), asset.height()],
            u64::try_from(asset.rgba16f_le().len()).map_err(|_| capacity_overflow())?,
        )?;
        let recipes = RecipePlan::new_with_dispatch(
            &layout,
            &self.capabilities,
            dfg_required,
            maximum_evaluations,
            self.diffuse_dispatch,
        )?;
        Ok(Arc::new(RequestDescriptor {
            identity,
            device_epoch: self.stream.device_epoch,
            limits: self.capabilities.limits.clone(),
            dispatch: self.diffuse_dispatch,
            maximum_evaluations,
            dfg_required,
            layout,
            recipes,
        }))
    }
}
