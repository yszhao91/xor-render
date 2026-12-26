//! Surface按真实程序身份构造增量变体；无关目录变化不重建已成功PSO。
use super::programs::{SurfaceProducerProgram, SurfaceVariant};
use crate::canvas_wgpu::{
    scene::{
        material_programs::{
            generate_controlled_one, generate_one, program_affects_surface, AuthorSceneDemand,
            ProgramCapacityLease, ProgramConsumer, ProgramShaderSource,
        },
        ScenePipelines,
    },
    CanvasRenderError,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use xor_asset::CompiledMaterialProgram;
pub(super) type VariantKey = ([u8; 32], u8, bool, u8);
pub(super) struct SpecializedSource {
    pub source: Arc<ProgramShaderSource>,
    pub family: u8,
    pub controlled: bool,
    pub program: Arc<CompiledMaterialProgram>,
}
pub(super) struct SurfaceAuthorDescriptor {
    pub source: Option<Arc<ProgramShaderSource>>,
    pub resource_family: u8,
    pub program: Option<Arc<CompiledMaterialProgram>>,
    pub specialized: BTreeMap<VariantKey, SpecializedSource>,
    pub retained: BTreeMap<VariantKey, SurfaceVariant>,
    pub passthrough: BTreeSet<[u8; 32]>,
    pub previous: Option<Arc<SurfaceProducerProgram>>,
    pub demand: AuthorSceneDemand,
}
pub(super) struct SurfaceAuthorInput {
    pub descriptor: SurfaceAuthorDescriptor,
    pub capacity: Option<ProgramCapacityLease>,
}
impl SurfaceAuthorDescriptor {
    pub(super) fn from_demand(
        d: &AuthorSceneDemand,
        p: &ScenePipelines,
        outputs: crate::canvas::CanvasAuxiliaryOutputs,
        taa: bool,
        dynamic: bool,
        previous: Option<Arc<SurfaceProducerProgram>>,
    ) -> Result<Option<Self>, CanvasRenderError> {
        if d.surface_programs().next().is_none() {
            return Ok(None);
        }
        let mut result = Self {
            source: None,
            resource_family: 0,
            program: None,
            specialized: BTreeMap::new(),
            retained: BTreeMap::new(),
            passthrough: BTreeSet::new(),
            previous,
            demand: d.clone(),
        };
        for (usage, program, mask, _) in d.surface_programs() {
            if !program_affects_surface(program) {
                result.passthrough.insert(usage.program);
                continue;
            }
            let family = resource_family(usage.family, program);
            let mut missing = 0u8;
            for raster in 0..4 {
                if mask & (1 << raster) == 0 {
                    continue;
                }
                let key = (usage.program, family, usage.controlled, raster);
                if result.specialized.contains_key(&key) || result.retained.contains_key(&key) {
                    continue;
                }
                if let Some(old) = result
                    .previous
                    .as_ref()
                    .and_then(|p| p.specialized.get(&key))
                {
                    result.retained.insert(key, old.clone());
                } else {
                    missing |= 1 << raster;
                }
            }
            if missing == 0 {
                continue;
            }
            let slots = 31
                | if family & 1 != 0 { 7 << 5 } else { 0 }
                | if family & 2 != 0 { 3 << 8 } else { 0 }
                | if family & 4 != 0 { 3 << 10 } else { 0 }
                | if family & 8 != 0 { 7 << 12 } else { 0 };
            let consumer = if (super::super::surface_memo::active(p, outputs, taa)
                || super::super::split_light::active(p, outputs, taa))
                && super::super::surface_memo::eligible(program)
            {
                ProgramConsumer::Main
            } else {
                ProgramConsumer::SurfaceRoughness
            };
            let patch = if usage.controlled {
                generate_controlled_one(program, consumer, slots)?
            } else {
                generate_one(program, consumer, slots)?
            };
            let source = super::import_resources::source(
                super::shader::source_dynamic(p, outputs, taa, dynamic),
                family,
            );
            let source = if matches!(consumer, ProgramConsumer::Main) {
                format!("{source}\n// XOR_COMPLETE_TERRAIN\n")
            } else {
                source
            };
            let source = Arc::new(patch.apply(
                source,
                ProgramConsumer::SurfaceRoughness,
                p.storage_instances,
            )?);
            for raster in 0..4 {
                if missing & (1 << raster) != 0 {
                    result.specialized.insert(
                        (usage.program, family, usage.controlled, raster),
                        SpecializedSource {
                            source: source.clone(),
                            family,
                            controlled: usage.controlled,
                            program: program.clone(),
                        },
                    );
                }
            }
        }
        Ok(Some(result))
    }
    pub(super) fn multiplier(&self) -> u32 {
        self.specialized.len() as u32
    }
    pub(super) fn variant(&self, source: &SpecializedSource) -> Self {
        Self {
            source: Some(source.source.clone()),
            resource_family: source.family,
            program: Some(source.program.clone()),
            specialized: BTreeMap::new(),
            retained: BTreeMap::new(),
            passthrough: BTreeSet::new(),
            previous: None,
            demand: AuthorSceneDemand::default(),
        }
    }
}
fn resource_family(family: usize, program: &CompiledMaterialProgram) -> u8 {
    (family & 143) as u8
        | if program.texture_mask() & (3 << 10) != 0 {
            4
        } else {
            0
        }
}
impl SurfaceProducerProgram {
    pub(super) fn has_author(&self) -> bool {
        self.author_demand.is_some()
    }
    pub(super) fn matches_author(&self, d: &AuthorSceneDemand) -> bool {
        self.author_demand.as_ref().map_or_else(
            || d.surface_programs().next().is_none(),
            |old| d.matches_snapshot(old),
        )
    }
    pub(super) fn matches_static_author(&self, d: &AuthorSceneDemand) -> bool {
        self.matches_author(d)
    }
    pub(super) fn retains_program(
        &self,
        key: &super::super::materials::MaterialBindingKey,
        raster: u8,
    ) -> bool {
        key.program_digest().is_some_and(|digest| {
            self.specialized.contains_key(&(
                digest,
                super::import_resources::family(key),
                key.control_key().is_some(),
                raster,
            ))
        })
    }
    pub(super) fn retain_author(
        &self,
        key: &super::super::materials::MaterialBindingKey,
        raster: u8,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) {
        if let Some(digest) = key.program_digest() {
            if let Some(variant) = self.specialized.get(&(
                digest,
                super::import_resources::family(key),
                key.control_key().is_some(),
                raster,
            )) {
                uploads.retain_author_program(variant.owner.clone());
            }
        }
    }
    pub(super) fn builtin(&self) -> Arc<Self> {
        let mut base = self.clone();
        base.author_demand = None;
        base.specialized.clear();
        base.passthrough.clear();
        Arc::new(base)
    }
}

#[cfg(test)]
mod tests;
