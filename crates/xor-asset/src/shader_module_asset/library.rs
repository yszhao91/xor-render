//! 独立模块的显式库配方和同次链接后的可发布来源目录。
use super::{ShaderModuleTarget, wire};
use crate::{AssetId, ImportedSourceProof};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, mem::size_of};
use xor_base::XorResult;
use xor_xsl::shader_module::{
    ShaderLibraryEntryStage, ShaderLibraryExport, ShaderLibraryValueType, ShaderModuleReflection,
    ShaderScalarKind,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleLibraryBinding {
    pub placeholder: String,
    pub export: String,
}

/// Worker 在同项目目录解析 ID，Asset Cook 保留实际作者路径和配方。
#[derive(Debug, Clone)]
pub struct ModuleLibraryRecipe {
    pub library_asset_id: AssetId,
    pub entry: String,
    pub exports: Vec<String>,
    pub bindings: Vec<ModuleLibraryBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Export {
    pub(super) name: String,
    args: Vec<String>,
    result: String,
    line: usize,
    column: usize,
}

/// 发布时固化的真实库导出和有效入口绑定；不保存IR或额外作者散列。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleLibraryReport {
    pub library_asset_id: AssetId,
    pub entry: String,
    #[serde(default, skip_serializing_if = "ShaderLibraryEntryStage::is_compute")]
    pub stage: ShaderLibraryEntryStage,
    pub bindings: Vec<ModuleLibraryBinding>,
    exports: Vec<Export>,
}

impl ModuleLibraryReport {
    pub(crate) fn capture(
        library_asset_id: AssetId,
        entry: &str,
        stage: ShaderLibraryEntryStage,
        bindings: &[ModuleLibraryBinding],
        exports: &[ShaderLibraryExport],
    ) -> XorResult<Self> {
        let exports = Export::capture(exports)?;
        Ok(Self {
            library_asset_id,
            entry: entry.into(),
            stage,
            bindings: bindings.to_vec(),
            exports,
        })
    }

    pub(super) fn validate(&self, main: AssetId, proof: &ImportedSourceProof) -> XorResult<()> {
        let [source] = proof.external.as_slice() else {
            return Err(wire::fail("链接Module必须且只能证明一项库源"));
        };
        if !self.library_asset_id.is_valid()
            || self.library_asset_id == main
            || [&source.project_path, &proof.main.project_path]
                .into_iter()
                .any(|path| {
                    !matches!(
                        super::ShaderModuleLanguage::from_path(std::path::Path::new(path)),
                        Ok(super::ShaderModuleLanguage::Wgsl)
                    )
                })
            || !valid_names(
                self.exports.iter().map(|export| export.name.as_str()),
                &self.bindings,
            )
            || !valid_name(&self.entry)
            || !self.exports.iter().all(Export::valid)
        {
            return Err(wire::fail("链接Module来源或导出目录无效"));
        }
        Ok(())
    }

    pub(super) fn owned_bytes(&self) -> usize {
        self.entry.capacity()
            + owned_catalog(
                &self.bindings,
                self.bindings.capacity(),
                &self.exports,
                self.exports.capacity(),
            )
    }
}

pub(super) fn owned_catalog(
    bindings: &[ModuleLibraryBinding],
    bindings_capacity: usize,
    exports: &[Export],
    exports_capacity: usize,
) -> usize {
    bindings_capacity * size_of::<ModuleLibraryBinding>()
        + bindings
            .iter()
            .map(|b| b.placeholder.capacity() + b.export.capacity())
            .sum::<usize>()
        + exports_capacity * size_of::<Export>()
        + exports
            .iter()
            .map(|item| {
                item.name.capacity()
                    + item.result.capacity()
                    + item.args.capacity() * size_of::<String>()
                    + item.args.iter().map(String::capacity).sum::<usize>()
            })
            .sum::<usize>()
}

pub(super) fn verify_entry(
    entry: &str,
    stage: ShaderLibraryEntryStage,
    target: ShaderModuleTarget,
    reflection: &ShaderModuleReflection,
) -> XorResult<()> {
    let entries = reflection
        .entries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.stage));
    if target != ShaderModuleTarget::baseline() || !stage.matches_entries(entry, entries) {
        return Err(wire::fail("链接Module发布记录未匹配声明入口、阶段或目标"));
    }
    Ok(())
}

impl Export {
    pub(super) fn capture(exports: &[ShaderLibraryExport]) -> XorResult<Vec<Self>> {
        exports
            .iter()
            .map(|export| {
                Ok(Export {
                    name: export.name.clone(),
                    args: export
                        .arguments
                        .iter()
                        .copied()
                        .map(value_type)
                        .collect::<XorResult<_>>()?,
                    result: value_type(export.result)?,
                    line: export.line,
                    column: export.column,
                })
            })
            .collect()
    }

    pub(super) fn valid(&self) -> bool {
        self.line != 0
            && self.column != 0
            && valid_type(&self.result)
            && self.args.iter().all(|name| valid_type(name))
    }
}

pub(super) fn valid_names<'a>(
    exports: impl ExactSizeIterator<Item = &'a str>,
    bindings: &[ModuleLibraryBinding],
) -> bool {
    let len = exports.len();
    let names = exports.collect::<BTreeSet<_>>();
    let mut placeholders = BTreeSet::new();
    matches!(len, 1..=64)
        && len == names.len()
        && names.iter().copied().all(valid_name)
        && matches!(bindings.len(), 1..=64)
        && bindings.iter().all(|binding| {
            valid_name(&binding.placeholder)
                && placeholders.insert(binding.placeholder.as_str())
                && names.contains(binding.export.as_str())
        })
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 2048 && !name.chars().any(char::is_whitespace)
}

fn value_type(value: ShaderLibraryValueType) -> XorResult<String> {
    let scalar = match (value.scalar.kind, value.scalar.width) {
        (ShaderScalarKind::Bool, 1) => "bool",
        (ShaderScalarKind::Uint, 4) => "u32",
        (ShaderScalarKind::Sint, 4) => "i32",
        (ShaderScalarKind::Float, 4) => "f32",
        _ => return Err(wire::fail("当前Library发布签名超出baseline标量合同")),
    };
    Ok(match value.lanes {
        1 => scalar.into(),
        2..=4 => format!("vec{}<{scalar}>", value.lanes),
        _ => return Err(wire::fail("当前Library发布签名的向量宽度无效")),
    })
}

fn valid_type(name: &str) -> bool {
    let valid_scalar = |name: &str| matches!(name, "bool" | "u32" | "i32" | "f32");
    valid_scalar(name)
        || ["vec2<", "vec3<", "vec4<"].into_iter().any(|prefix| {
            name.strip_prefix(prefix)
                .and_then(|suffix| suffix.strip_suffix('>'))
                .is_some_and(valid_scalar)
        })
}
