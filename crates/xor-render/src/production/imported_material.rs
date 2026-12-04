//! `xor-asset` 材质载荷到生产渲染材质的唯一转换边界。

use std::sync::Arc;
use xor_asset::{
    CompiledMaterialProgram, MaterialGraphOverride, MaterialPayload, ReadyMaterialProgram,
};
use xor_base::{XorError, XorResult};
mod mapping;
use mapping::{map_surface, map_textures};

use super::{
    RenderMaterialAsset, RenderMaterialInstanceAsset, RenderMaterialOverrides,
    RenderMaterialSurface, RenderMaterialTextures,
};

/// `.xmt` 可以描述基础材质，也可以通过 `parent` 描述材质实例。
#[derive(Debug, Clone, PartialEq)]
pub enum ImportedRenderMaterial {
    Material(RenderMaterialAsset),
    Instance(RenderMaterialInstanceAsset),
}

/// 将当前`.xmt`载荷转换成生产渲染资产；便利入口允许内联Graph，外源引用须先Cook。
///
/// `resolve_dependency` 由宿主提供，因此编辑器可把虚拟路径解析成稳定资产键，
/// 运行时也可以直接保留打包后的逻辑键。
pub fn material_from_payload(
    key: impl Into<String>,
    revision: u64,
    payload: &MaterialPayload,
    resolve_dependency: impl Fn(&str) -> String,
) -> XorResult<ImportedRenderMaterial> {
    payload.validate()?;
    // 内联Graph作者只浅克隆原Arc，临时归一为同一Cook合同；不修改调用者作者。
    let normalized = if let Some(MaterialGraphOverride::Graph(graph)) = &payload.graph {
        let mut cooked = payload.clone();
        cooked.artifact = Some(
            xor_asset::MaterialProgramArtifact::Graph {
                graph: graph.clone(),
            }
            .into(),
        );
        cooked.graph = None;
        Some(cooked)
    } else {
        None
    };
    let cooked = normalized.as_ref().unwrap_or(payload);
    // 外源XSL/WGSL引用必须先经Importer/Cook，不能按Builtin装配。
    cooked.validate_cooked_program()?;
    let compiled = cooked.compile_ready_program("material-payload.xmt", None)?;
    material_from_payload_with_ready_program(key, revision, cooked, resolve_dependency, compiled)
}

/// `.xmt`的Cook/Ready装配复用同次作者产物；未Cook引用、作者Graph和身份错配均失败。
/// 当前作者合同及统一Cook程序合同都必须验证，不能以无编译结果为由回退内建。
pub fn material_from_payload_with_compiled_program(
    key: impl Into<String>,
    revision: u64,
    payload: &MaterialPayload,
    resolve_dependency: impl Fn(&str) -> String,
    compiled: Option<Arc<CompiledMaterialProgram>>,
) -> XorResult<ImportedRenderMaterial> {
    material_from_payload_with_ready_program(
        key,
        revision,
        payload,
        resolve_dependency,
        compiled.map(ReadyMaterialProgram::from_surface),
    )
}

/// Worker按用途发布的同次成功pair；Post只进入原material定义目录，不成为Surface热输入。
pub fn material_from_payload_with_ready_program(
    key: impl Into<String>,
    revision: u64,
    payload: &MaterialPayload,
    resolve_dependency: impl Fn(&str) -> String,
    compiled: Option<Arc<ReadyMaterialProgram>>,
) -> XorResult<ImportedRenderMaterial> {
    payload.validate_cooked_program()?;
    let artifact = payload.program_artifact();
    let disabled = matches!(payload.graph, Some(MaterialGraphOverride::Disabled));
    let program_override = match (artifact.as_ref(), &compiled, disabled) {
        (None, None, false) => None,
        (None, None, true) => Some(super::material::MaterialProgramOverride::Disabled),
        (Some(artifact), Some(program), false) if program.matches_artifact(artifact) => program
            .surface()
            .map(|surface| super::material::MaterialProgramOverride::Program(surface.clone())),
        _ => return Err(XorError::message("材质程序Ready编译结果与同次作者源不一致")),
    };
    let key = key.into();
    if payload.domain == xor_asset::MaterialDomain::PostProcess {
        return Ok(ImportedRenderMaterial::Material(RenderMaterialAsset {
            key,
            revision,
            label: payload.name.clone(),
            surface: Default::default(),
            textures: Default::default(),
            program: compiled,
            named_parameters: Default::default(),
        }));
    }
    let textures = map_textures(&payload.textures, &resolve_dependency);
    if let Some(parent) = payload.parent.as_deref() {
        return Ok(ImportedRenderMaterial::Instance(
            RenderMaterialInstanceAsset {
                key,
                revision,
                label: payload.name.clone(),
                parent: resolve_dependency(parent),
                overrides: RenderMaterialOverrides {
                    mask_coverage: payload.parameters.mask_coverage,
                    base_color: payload.parameters.base_color,
                    metallic: payload.parameters.metallic,
                    roughness: payload.parameters.roughness,
                    emissive_color: payload.parameters.emissive_color,
                    emissive_strength: payload.parameters.emissive_strength,
                    normal_scale: payload.parameters.normal_scale,
                    occlusion_strength: payload.parameters.occlusion_strength,
                    unlit: payload.parameters.unlit,
                    double_sided: payload.parameters.double_sided,
                    alpha_mode: payload.parameters.alpha_mode,
                    alpha_cutoff: payload.parameters.alpha_cutoff,
                    textures,
                    clearcoat: payload.parameters.clearcoat,
                    specular: payload.parameters.specular,
                    ior: payload.parameters.ior,
                    transmission: payload.parameters.transmission,
                    volume: payload.parameters.volume,
                    anisotropy: payload.parameters.anisotropy,
                    sheen: payload.parameters.sheen,
                    program: program_override,
                    named_parameters: payload.parameters.named.clone(),
                },
            },
        ));
    }
    Ok(ImportedRenderMaterial::Material(RenderMaterialAsset {
        key,
        revision,
        label: payload.name.clone(),
        surface: map_surface(&payload.parameters),
        textures,
        program: compiled,
        named_parameters: payload.parameters.named.clone(),
    }))
}

#[cfg(test)]
mod raster_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod program_tests;
