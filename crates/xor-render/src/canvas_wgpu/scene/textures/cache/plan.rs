//! 整批准入装配；稳定缓存目录以Arc身份复用，实际分配身份仍由资源owner负责。
mod build;
mod physical;
use super::super::{TextureCache, TextureDeviceProfile, TexturePolicies};
use super::{Revision, TexturePlanBase, TexturePlanMode, TextureUpdatePlan};
use crate::{
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
    production::RenderAssetSnapshot,
};
use std::collections::HashMap;

impl TextureCache {
    pub(in crate::canvas_wgpu::scene) fn plan(
        cache: Option<&Self>,
        assets: &RenderAssetSnapshot,
        profile: &TextureDeviceProfile,
        max_chunk: u64,
        mode: TexturePlanMode,
        budget: &ResourceBudget,
        policies: TexturePolicies,
    ) -> Result<TextureUpdatePlan, CanvasRenderError> {
        if policies.residency == crate::production::MaterialTextureResidencyPolicy::Auto {
            return super::super::streaming::auto_plan::plan(
                cache, assets, profile, max_chunk, budget, policies, mode,
            );
        }
        let revisions = cache.map_or_else(HashMap::new, |cache| {
            cache
                .textures
                .iter()
                .map(|(key, texture)| (key.as_str(), texture.revision))
                .collect()
        });
        let mut plan = build::plan(
            &revisions,
            assets,
            profile,
            max_chunk,
            (
                TexturePlanBase {
                    mode,
                    fallback_needed: cache.is_none(),
                },
                cache.map(|c| &c.normal_moments),
                cache.map(|c| &c.textures),
            ),
            budget,
            policies,
        )?;
        if let Some(cache) = cache {
            if plan.residency_directory == cache.residency_directory {
                plan.residency_directory = std::sync::Arc::clone(&cache.residency_directory);
            }
            if plan.encoding_decisions == cache.encoding_decisions {
                plan.encoding_decisions = std::sync::Arc::clone(&cache.encoding_decisions);
            }
        }
        Ok(plan)
    }
}
impl TextureUpdatePlan {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene::textures::cache) fn new_with_profile(
        revisions: &HashMap<&str, Revision>,
        assets: &RenderAssetSnapshot,
        profile: &TextureDeviceProfile,
        max_chunk: u64,
        base: TexturePlanBase,
        budget: &ResourceBudget,
        policies: TexturePolicies,
    ) -> Result<Self, CanvasRenderError> {
        build::plan(
            revisions,
            assets,
            profile,
            max_chunk,
            (base, None, None),
            budget,
            policies,
        )
    }
    /// 原纯CPU合同保持RGBA8默认；生产必须传实际Device冻结profile。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene::textures::cache) fn new(
        revisions: &HashMap<&str, Revision>,
        assets: &RenderAssetSnapshot,
        limits: &wgpu::Limits,
        max_chunk: u64,
        base: TexturePlanBase,
        budget: &ResourceBudget,
        policy: crate::production::MaterialTextureResidencyPolicy,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_profile(
            revisions,
            assets,
            &TextureDeviceProfile::for_test(limits.clone(), false),
            max_chunk,
            base,
            budget,
            TexturePolicies::rgba8(policy),
        )
    }
}
