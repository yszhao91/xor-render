//! 实际材质分支与生产resolve_material同序；不提升被覆盖字段为依赖。
use super::{invalid, RenderSceneAssetsError};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    production::{
        validate_material_texture_mip_usage, CompiledMaterialLibrary, RenderAssetSnapshot,
        RenderMaterialTextures, RenderTextureAsset,
    },
};
use std::collections::HashMap;

pub(super) fn validate(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    materials: &CompiledMaterialLibrary,
) -> Result<(), RenderSceneAssetsError> {
    let meshes = assets
        .meshes
        .iter()
        .map(|m| (m.key.as_str(), m))
        .collect::<HashMap<_, _>>();
    let textures = assets
        .textures
        .iter()
        .map(|t| (t.key.as_str(), t))
        .collect::<HashMap<_, _>>();
    let chains = assets
        .mesh_lods
        .iter()
        .map(|c| (c.base_mesh_key.as_str(), c))
        .collect::<HashMap<_, _>>();
    for object in &scene.objects {
        if let Some(key) = &object.mesh_asset {
            let mesh = meshes
                .get(key.as_str())
                .ok_or_else(|| invalid("网格引用", &object.id, format!("网格不存在：{key}")))?;
            check_mesh(materials, &textures, object, mesh)?;
            // 同一作者材质作用于各LOD子槽；不能让打包接受GPU未来会拒绝的UV1缺层。
            if let Some(chain) = chains.get(key.as_str()) {
                for level in &chain.levels {
                    let mesh = meshes
                        .get(level.mesh_key.as_str())
                        .ok_or_else(|| invalid("LOD引用", &object.id, "实际层不存在"))?;
                    check_mesh(materials, &textures, object, mesh)?;
                }
            }
        } else {
            check_branch(
                materials,
                &textures,
                object,
                object.material.selected_key(0, None),
                false,
            )?;
        }
    }
    Ok(())
}

fn check_mesh(
    materials: &CompiledMaterialLibrary,
    textures: &HashMap<&str, &RenderTextureAsset>,
    object: &crate::canvas_scene::CanvasSceneObject,
    mesh: &crate::production::RenderMeshAsset,
) -> Result<(), RenderSceneAssetsError> {
    for slot in &mesh.submeshes {
        let requested = object.material.selected_key(
            slot.material_slot as usize,
            slot.default_material.as_deref(),
        );
        check_branch(materials, textures, object, requested, slot.uv1_available)?;
        library_surface(materials, object, requested).validate_anisotropy_geometry(
            library_textures(materials, object, requested),
            mesh,
            slot,
        )?;
        super::glass::validate_metric(
            library_surface(materials, object, requested),
            library_textures(materials, object, requested),
            slot.volume_transform,
            &object.id,
        )?;
    }
    Ok(())
}

fn check_branch(
    library: &CompiledMaterialLibrary,
    textures: &HashMap<&str, &RenderTextureAsset>,
    object: &crate::canvas_scene::CanvasSceneObject,
    requested: Option<&str>,
    uv1_available: bool,
) -> Result<(), RenderSceneAssetsError> {
    if let Some(key) = requested.filter(|key| !key.is_empty()) {
        let material = library
            .get(key)
            .ok_or_else(|| invalid("材质引用", &object.id, format!("材质不存在：{key}")))?;
        if !uv1_available && material.program.as_ref().is_some_and(|p| p.uses_uv1()) {
            return Err(invalid("材质程序UV", &object.id, "程序需要实际缺失的UV1"));
        }
        // 只取当前分支实际resolved五槽；被它覆盖的inline/default不升级为依赖。
        crate::production::validate_material_mask_coverage(
            &material.surface,
            &material.textures,
            material.program.is_some(),
            material
                .textures
                .base_color
                .as_deref()
                .and_then(|key| textures.get(key))
                .and_then(|t| t.mip_provenance),
        )
        .map_err(|e| invalid("Mask覆盖来源", &object.id, e))?;
        return check_textures(textures, &material.textures, &object.id, uv1_available);
    }
    object
        .material
        .inline_surface
        .validate_surface_layers(&object.material.inline_textures)
        .and_then(|_| {
            object
                .material
                .inline_surface
                .validate_clearcoat(&object.material.inline_textures)
        })
        .and_then(|_| {
            object
                .material
                .inline_surface
                .validate_specular(&object.material.inline_textures)
        })
        .and_then(|_| {
            object
                .material
                .inline_surface
                .validate_glass(&object.material.inline_textures)
        })
        .and_then(|_| object.material.inline_surface.validate())
        .map_err(|error| invalid("内联材质", &object.id, error))?;
    crate::production::validate_material_mask_coverage(
        &object.material.inline_surface,
        &object.material.inline_textures,
        matches!(
            &object.material.inline_graph,
            Some(xor_asset::MaterialGraphOverride::Graph(_))
        ),
        object
            .material
            .inline_textures
            .base_color
            .as_deref()
            .and_then(|key| textures.get(key))
            .and_then(|t| t.mip_provenance),
    )
    .map_err(|e| invalid("Mask覆盖来源", &object.id, e))?;
    check_textures(
        textures,
        &object.material.inline_textures,
        &object.id,
        uv1_available,
    )
}

fn check_textures(
    keys: &HashMap<&str, &RenderTextureAsset>,
    textures: &RenderMaterialTextures,
    owner: &str,
    uv1_available: bool,
) -> Result<(), RenderSceneAssetsError> {
    textures
        .validate_coordinates()
        .map_err(|e| invalid("纹理坐标", owner, e))?;
    if textures.used_uv1() && !uv1_available {
        return Err(invalid(
            "纹理坐标",
            owner,
            "实际槽选择UV1但对应基元没有提供UV1",
        ));
    }
    super::surface_layers::validate_roles(textures, keys, owner)?;
    for key in textures.texture_keys() {
        if !keys.contains_key(key) {
            return Err(invalid("纹理引用", owner, format!("纹理不存在：{key}")));
        }
    }
    if let Some(coat) = &textures.clearcoat {
        for key in coat.dependencies() {
            if keys.get(key).is_some_and(|t| t.srgb) {
                return Err(invalid(
                    "涂层纹理角色",
                    owner,
                    "涂层Data/Normal三槽必须线性，不能引用srgb primary",
                ));
            }
        }
    }
    if let Some(spec) = &textures.specular {
        for (key, srgb) in [
            (spec.factor.as_deref(), false),
            (spec.color.as_deref(), true),
        ] {
            if let Some(key) = key {
                if keys.get(key).is_some_and(|t| t.srgb != srgb) {
                    return Err(invalid(
                        "高光纹理角色",
                        owner,
                        "factor必须线性Data，color必须sRGB颜色",
                    ));
                }
            }
        }
    }
    for key in textures
        .transmission
        .as_ref()
        .into_iter()
        .flat_map(|v| v.dependencies())
        .chain(
            textures
                .volume
                .as_ref()
                .into_iter()
                .flat_map(|v| v.dependencies()),
        )
    {
        if keys.get(key).is_some_and(|v| v.srgb) {
            return Err(invalid("玻璃纹理角色", owner, "透射R/厚度G必须线性Data"));
        }
    }
    validate_material_texture_mip_usage(textures, |key| {
        keys.get(key).and_then(|texture| texture.mip_provenance)
    })
    .map_err(|error| invalid("纹理mip用途", owner, error))
}

fn library_surface<'a>(
    library: &'a CompiledMaterialLibrary,
    object: &'a crate::canvas_scene::CanvasSceneObject,
    key: Option<&str>,
) -> &'a crate::production::RenderMaterialSurface {
    key.and_then(|k| library.get(k))
        .map_or(&object.material.inline_surface, |v| &v.surface)
}
fn library_textures<'a>(
    library: &'a CompiledMaterialLibrary,
    object: &'a crate::canvas_scene::CanvasSceneObject,
    key: Option<&str>,
) -> &'a RenderMaterialTextures {
    key.and_then(|k| library.get(k))
        .map_or(&object.material.inline_textures, |v| &v.textures)
}
