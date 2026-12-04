//! 明确的一次 Compute 链接计划与发布来源，加在原 Module 封套上。
use super::library::{Export, valid_name, valid_names, verify_entry};
use super::{
    ModuleLibraryBinding, ModuleLibraryRecipe, ModuleLibraryReport, ShaderModuleLanguage, wire,
};
use crate::{AssetId, ImportedSourceProof};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, mem::size_of, path::Path};
use xor_base::XorResult;
use xor_xsl::shader_module::{
    ShaderLibraryEntryStage, ShaderLibraryExport, ShaderModuleReflection, ShaderModuleTarget,
};

/// 一个明确的项目库资产及其导出/导入目录。
#[derive(Debug, Clone, Serialize)]
pub struct ModuleLibrarySourceRecipe {
    pub library_asset_id: AssetId,
    pub exports: Vec<String>,
    pub bindings: Vec<ModuleLibraryBinding>,
}

/// 同一 Compute 入口的一次编译计划；所有作者先由同一项目目录解析。
#[derive(Debug, Clone)]
pub struct ModuleLibraryLinkRecipe {
    pub entry: String,
    pub stage: ShaderLibraryEntryStage,
    pub libraries: Vec<ModuleLibrarySourceRecipe>,
}

impl From<ModuleLibraryRecipe> for ModuleLibraryLinkRecipe {
    fn from(recipe: ModuleLibraryRecipe) -> Self {
        Self {
            entry: recipe.entry,
            stage: ShaderLibraryEntryStage::Compute,
            libraries: vec![ModuleLibrarySourceRecipe {
                library_asset_id: recipe.library_asset_id,
                exports: recipe.exports,
                bindings: recipe.bindings,
            }],
        }
    }
}

impl ModuleLibraryLinkRecipe {
    pub(crate) fn normalize(
        &mut self,
        consumer: AssetId,
        target: ShaderModuleTarget,
    ) -> XorResult<()> {
        self.libraries
            .sort_by_key(|group| group.library_asset_id.as_u64());
        for group in &mut self.libraries {
            group.exports.sort();
            group
                .bindings
                .sort_by(|a, b| a.placeholder.cmp(&b.placeholder));
            if !valid_names(group.exports.iter().map(String::as_str), &group.bindings) {
                return Err(wire::fail("独立 Library 的显式导出或绑定无效"));
            }
        }
        if target != ShaderModuleTarget::baseline()
            || !valid_directory(
                &self.entry,
                consumer,
                self.libraries
                    .iter()
                    .map(|group| (group.library_asset_id, group.bindings.as_slice())),
            )
        {
            return Err(wire::fail("独立 Library 的身份、入口、目标或绑定无效"));
        }
        Ok(())
    }

    pub(crate) fn cook_options(&self) -> XorResult<String> {
        if !self.stage.is_compute() {
            return serde_json::to_string(&(self.stage, &self.entry, &self.libraries))
                .map_err(wire::fail);
        }
        match self.libraries.as_slice() {
            // 同一单库作者继续使用原 Cook 配方表示。
            [group] => serde_json::to_string(&(
                group.library_asset_id,
                &self.entry,
                &group.exports,
                &group.bindings,
            )),
            _ => serde_json::to_string(&(&self.entry, &self.libraries)),
        }
        .map_err(wire::fail)
    }
}

/// 与一项原 SourceProof 精确对应的真实库及其导出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleLibrarySourceReport {
    pub library_asset_id: AssetId,
    pub project_path: String,
    pub bindings: Vec<ModuleLibraryBinding>,
    exports: Vec<Export>,
}

/// 发布阶段的多库签名与依赖。源码字节及散列仍由原 SourceProof 保存。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleLibrariesReport {
    pub entry: String,
    #[serde(default, skip_serializing_if = "ShaderLibraryEntryStage::is_compute")]
    pub stage: ShaderLibraryEntryStage,
    pub libraries: Vec<ModuleLibrarySourceReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum LibraryPublication {
    Single(ModuleLibraryReport),
    Multiple(ModuleLibrariesReport),
}

impl LibraryPublication {
    pub(crate) fn capture<'a>(
        recipe: &ModuleLibraryLinkRecipe,
        sources: impl IntoIterator<Item = (&'a str, &'a [ShaderLibraryExport])>,
    ) -> XorResult<Self> {
        let mut sources = sources.into_iter();
        if let [single] = recipe.libraries.as_slice() {
            let (_, exports) = sources
                .next()
                .ok_or_else(|| wire::fail("缺少实际Library来源"))?;
            return ModuleLibraryReport::capture(
                single.library_asset_id,
                &recipe.entry,
                recipe.stage,
                &single.bindings,
                exports,
            )
            .map(Self::Single);
        }
        let libraries = recipe
            .libraries
            .iter()
            .map(|group| {
                let (project_path, exports) = sources
                    .next()
                    .ok_or_else(|| wire::fail("缺少实际Library来源"))?;
                Ok(ModuleLibrarySourceReport {
                    library_asset_id: group.library_asset_id,
                    project_path: project_path.into(),
                    bindings: group.bindings.clone(),
                    exports: Export::capture(exports)?,
                })
            })
            .collect::<XorResult<_>>()?;
        Ok(Self::Multiple(ModuleLibrariesReport {
            entry: recipe.entry.clone(),
            stage: recipe.stage,
            libraries,
        }))
    }

    pub(super) fn validate(&self, main: AssetId, proof: &ImportedSourceProof) -> XorResult<()> {
        match self {
            Self::Single(report) => report.validate(main, proof),
            Self::Multiple(report) => report.validate(main, proof),
        }
    }

    pub(super) fn verify_entry(
        &self,
        target: ShaderModuleTarget,
        reflection: &ShaderModuleReflection,
    ) -> XorResult<()> {
        let (entry, stage) = match self {
            Self::Single(value) => (&value.entry, value.stage),
            Self::Multiple(value) => (&value.entry, value.stage),
        };
        verify_entry(entry, stage, target, reflection)
    }

    pub(super) fn owned_bytes(&self) -> usize {
        match self {
            Self::Single(value) => value.owned_bytes(),
            Self::Multiple(value) => {
                value.entry.capacity()
                    + value.libraries.capacity() * size_of::<ModuleLibrarySourceReport>()
                    + value
                        .libraries
                        .iter()
                        .map(ModuleLibrarySourceReport::owned_bytes)
                        .sum::<usize>()
            }
        }
    }
}

impl ModuleLibrariesReport {
    fn validate(&self, main: AssetId, proof: &ImportedSourceProof) -> XorResult<()> {
        let shader = |path: &str| {
            matches!(
                ShaderModuleLanguage::from_path(Path::new(path)),
                Ok(ShaderModuleLanguage::Wgsl)
            )
        };
        // 原 Cooker 以稳定资产 ID 排序，并以相同顺序捕获外源。
        if !matches!(self.libraries.len(), 2..=64)
            || self.libraries.len() != proof.external.len()
            || !shader(&proof.main.project_path)
            || !self
                .libraries
                .iter()
                .zip(&proof.external)
                .all(|(library, source)| {
                    library.project_path == source.project_path && shader(&source.project_path)
                })
            || !valid_directory(
                &self.entry,
                main,
                self.libraries
                    .iter()
                    .map(|group| (group.library_asset_id, group.bindings.as_slice())),
            )
            || !self
                .libraries
                .windows(2)
                .all(|pair| pair[0].library_asset_id.as_u64() < pair[1].library_asset_id.as_u64())
            || !self.libraries.iter().all(|library| {
                valid_names(
                    library.exports.iter().map(|export| export.name.as_str()),
                    &library.bindings,
                ) && library.exports.iter().all(Export::valid)
            })
        {
            return Err(wire::fail("多库发布来源必须与原来源证明逐项匹配"));
        }
        Ok(())
    }
}

impl ModuleLibrarySourceReport {
    fn owned_bytes(&self) -> usize {
        self.project_path.capacity()
            + super::library::owned_catalog(
                &self.bindings,
                self.bindings.capacity(),
                &self.exports,
                self.exports.capacity(),
            )
    }
}

fn valid_directory<'a>(
    entry: &str,
    consumer: AssetId,
    groups: impl Iterator<Item = (AssetId, &'a [ModuleLibraryBinding])>,
) -> bool {
    let mut ids = BTreeSet::new();
    let mut slots = BTreeSet::new();
    let mutual = groups.into_iter().all(|(id, bindings)| {
        id.is_valid()
            && id != consumer
            && ids.insert(id.as_u64())
            && !bindings.is_empty()
            && bindings
                .iter()
                .all(|binding| slots.insert(binding.placeholder.as_str()) && slots.len() <= 64)
    });
    valid_name(entry) && mutual && !ids.is_empty()
}
