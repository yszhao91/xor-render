//! 按真实程序身份复用原稀疏PSO与数量Owner；不绑定全目录ordinal。
mod factory;
mod preparation;
mod selection;
mod shadow;
pub(in crate::canvas_wgpu::scene) use shadow::AuthorShadowDemand;
#[cfg(test)]
mod test_access;
use super::{raster::SurfacePipelines, TransparentPipelines};
use crate::canvas_wgpu::scene::material_programs::{
    AuthorProgramDirectory, AuthorProgramOwner, AuthorRasterRole, AuthorSceneDemand,
    AuthorVariantKey, ProgramCounter, ProgramShaderPatch,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use xor_asset::CompiledMaterialProgram;
#[derive(Clone, Default)]
pub(in crate::canvas_wgpu::scene) struct AuthorPrograms {
    pub counter: ProgramCounter,
    catalog_digest: Option<[u8; 32]>,
    variants: BTreeMap<AuthorVariantKey, Arc<AuthorFamily>>,
    shadow_variants: BTreeMap<shadow::ShadowKey, Arc<shadow::ShadowFamily>>,
    mask_programs: BTreeSet<[u8; 32]>,
    shadow_snapshot: Option<([u8; 32], AuthorShadowDemand)>,
}
pub(super) struct AuthorFamily {
    resource_key: usize,
    surface: SurfacePipelines,
    material_layout: wgpu::BindGroupLayout,
    transparent: Option<TransparentPipelines>,
    pub owner: Arc<AuthorProgramOwner>,
}
pub(super) struct PendingFamily {
    program: Arc<CompiledMaterialProgram>,
    patch: ProgramShaderPatch,
    missing: Vec<AuthorVariantKey>,
}
pub(in crate::canvas_wgpu::scene) struct AuthorStage {
    demand: AuthorSceneDemand,
    pending: BTreeMap<AuthorVariantKey, PendingFamily>,
    count: u32,
    shadow: Option<shadow::ShadowStage>,
}
pub(in crate::canvas_wgpu::scene) struct AuthorCandidate {
    directory: Option<Arc<AuthorProgramDirectory>>,
    variants: BTreeMap<AuthorVariantKey, Arc<AuthorFamily>>,
    shadow: Option<shadow::ShadowCandidate>,
}
impl AuthorPrograms {
    pub(in crate::canvas_wgpu::scene) fn publish(&mut self, candidate: Option<AuthorCandidate>) {
        if let Some(candidate) = candidate {
            // 仅撤已从成功目录删除的程序；旧encoded读者仍保原Owner/票据。
            self.variants.retain(|key, _| {
                candidate
                    .directory
                    .as_ref()
                    .is_some_and(|directory| directory.get(&key.program).is_some())
            });
            self.variants.extend(candidate.variants);
            if let Some(shadow) = candidate.shadow {
                self.shadow_variants.retain(|key, _| {
                    candidate
                        .directory
                        .as_ref()
                        .is_some_and(|directory| directory.get(&key.program).is_some())
                });
                self.shadow_variants.extend(shadow.variants);
                self.mask_programs = shadow.masks;
                self.shadow_snapshot = Some(shadow.snapshot);
            }
            self.catalog_digest = candidate.directory.as_ref().map(|d| d.digest());
        }
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_control_family_count(&self) -> usize {
        self.variants.keys().filter(|key| key.controlled).count()
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_shadow_family_count(&self) -> usize {
        self.shadow_variants.len()
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_owners(&self) -> Vec<Arc<AuthorProgramOwner>> {
        self.variants
            .values()
            .map(|family| family.owner.clone())
            .chain(
                self.shadow_variants
                    .values()
                    .map(|family| family.owner.clone()),
            )
            .collect()
    }
}
impl AuthorStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        self.count
    }
}

impl AuthorCandidate {
    pub(in crate::canvas_wgpu::scene) fn directory(&self) -> Option<&AuthorProgramDirectory> {
        self.directory.as_deref()
    }
}
