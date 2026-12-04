//! 完整模型的共同冷映射。几何/材质规则仍调用原 Owner，宿主不能另写默认材质替身。
use super::{
    material_from_model, mesh_from_model, RenderAssetSnapshot, RenderNormalMomentAsset,
    RenderTextureAsset, RenderTextureMip,
};
use xor_asset::importers::model_importer::{ModelData, ModelTextureReference};
use xor_base::XorResult;

/// 将同一模型的所有基元、材质和用途纹理映射到原生产资产银行。
pub fn assets_from_model(
    key: &str,
    revision: u64,
    model: &ModelData,
) -> XorResult<RenderAssetSnapshot> {
    let mesh = mesh_from_model(key.into(), revision, model)?;
    let materials = materials_from_model(key, revision, model)?;
    let mut textures = Vec::new();
    let mut normal_statistics = Vec::new();
    for image in &model.images {
        let key = ModelTextureReference {
            image: image.image,
            recipe: image.recipe,
            uv_transform: Default::default(),
            sampler: Default::default(),
        }
        .asset_key(key)?;
        let texture = RenderTextureAsset {
            key,
            revision,
            srgb: image.texture.srgb,
            mip_provenance: image.texture.mip_provenance,
            cooked_bc7: image.texture.cooked_bc7.clone(),
            mips: image
                .texture
                .mips
                .iter()
                .map(|m| RenderTextureMip {
                    width: m.width,
                    height: m.height,
                    rgba8: m.rgba8.clone(),
                })
                .collect(),
        };
        if let Some(statistics) = RenderNormalMomentAsset::from_payload(&texture, &image.texture)? {
            normal_statistics.push(statistics);
        }
        textures.push(texture);
    }
    Ok(RenderAssetSnapshot {
        meshes: vec![mesh],
        materials,
        textures,
        normal_statistics,
        ..Default::default()
    })
}

/// source_index 可稀疏；无源材质使用规范 default 键，不与 material0 混淆。
pub fn materials_from_model(
    key: &str,
    revision: u64,
    model: &ModelData,
) -> XorResult<Vec<super::RenderMaterialAsset>> {
    model
        .materials
        .iter()
        .map(|m| {
            let suffix = m
                .source_index
                .map_or_else(|| "default".into(), |i| i.to_string());
            material_from_model(format!("{key}#material:{suffix}"), revision, m, |r| {
                r.asset_key(key)
            })
        })
        .collect()
}

/// 模型包的大块载荷字节；不冒称分配器 RSS、字符串或后端实际显存。
/// 本函数只接受此模块生成的静态模型包，不代表所有 RenderAssetSnapshot 类型。
pub fn static_payload_bytes(assets: &RenderAssetSnapshot) -> Result<u64, String> {
    let mut total = 0u64;
    let mut add = |bytes: u64| -> Result<(), String> {
        total = total.checked_add(bytes).ok_or("模型载荷字节溢出")?;
        Ok(())
    };
    for mesh in &assets.meshes {
        if mesh.animation.is_some() {
            return Err("静态瓦片不接收动画载荷".into());
        }
        add(std::mem::size_of_val(mesh.vertices.as_ref()) as u64)?;
        add(std::mem::size_of_val(mesh.indices.as_ref()) as u64)?;
        if let Some(uv) = &mesh.uv1 {
            add(std::mem::size_of_val(uv.as_ref()) as u64)?;
        }
        add(std::mem::size_of_val(mesh.submeshes.as_slice()) as u64)?;
    }
    for texture in &assets.textures {
        if texture.cooked_bc7.is_some() {
            return Err("此静态载荷账本要求原 RGBA8 解码配置".into());
        }
        for mip in &texture.mips {
            add(mip.rgba8.len() as u64)?;
        }
    }
    for stats in &assets.normal_statistics {
        add(stats.chain.logical_bytes().map_err(|e| e.to_string())?)?;
    }
    Ok(total)
}
