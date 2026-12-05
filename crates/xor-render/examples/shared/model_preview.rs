//! 原生与Web共用的模型展示投影；几何/纹理保原Arc，几何计算归RCMG。
use rcmg_geometry::{Box3, Point3};
use serde_json::{Value, json};
use xor_asset::importers::model_importer::ModelData;
use xor_render::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    production::{
        RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, model_bundle::assets_from_model,
        validate_render_scene_assets,
    },
};

/// 仅供观察的整体等比展示位姿；不改源顶点、材质、mip或作者实际单位。
pub struct PreparedModel {
    pub assets: RenderAssetSnapshot,
    pub object: CanvasSceneObject,
    pub ground_y: f32,
    pub report: Value,
}

/// 只将原ModelData投影到已有资产银行与展示位姿；不拥有导入/材质算法。
pub fn prepare(key: &str, revision: u64, model: &ModelData) -> Result<PreparedModel, String> {
    let assets = assets_from_model(key, revision, model).map_err(|e| e.to_string())?;
    let mesh = assets.meshes.first().ok_or("真实模型没有网格")?;
    let bounds = bounds(mesh)?;
    let center = bounds.center();
    let center = [center.x(), center.y(), center.z()];
    let extent = bounds.size();
    let extent = [extent.x(), extent.y(), extent.z()];
    let max_extent = extent.into_iter().fold(0.0_f64, f64::max);
    if !max_extent.is_finite() || max_extent <= 0.0 {
        return Err("真实PBR模型包围盒没有非零有限尺寸".into());
    }
    let scale = (2.0 / max_extent) as f32;
    if !scale.is_finite() || scale <= 0.0 {
        return Err("真实PBR模型等比展示缩放不可表示".into());
    }
    let mut object = CanvasSceneObject::new(key, CanvasSceneShape::Plane);
    object.mesh_asset = Some(key.into());
    object.scale = [scale; 3];
    object.position = center.map(|value| (-value * f64::from(scale)) as f32);
    if object.position.iter().any(|value| !value.is_finite()) {
        return Err("真实PBR模型居中位移不可表示".into());
    }
    // 空slots保原submesh默认材质，不能将三种作者材质替换成一个内联色。
    let ground_y = (-extent[1] * f64::from(scale) * 0.5 - 0.02) as f32;
    validate_render_scene_assets(
        &CanvasSceneSnapshot {
            objects: vec![object.clone()],
            ..Default::default()
        },
        &assets,
    )
    .map_err(|e| e.to_string())?;
    let report = json!({
        "source_kind":model.source_kind,"selected_scene":model.selected_scene,
        "source_material_count":model.source_material_count,
        "source_primitives":model.meshes.iter().map(|m|m.source).collect::<Vec<_>>(),
        "tangent_diagnostics":model.meshes.iter().map(|m|json!({"source":m.source,"diagnostics":m.tangent_diagnostics})).collect::<Vec<_>>(),
        "bounds":{"minimum":[bounds.min.x(),bounds.min.y(),bounds.min.z()],
            "maximum":[bounds.max.x(),bounds.max.y(),bounds.max.z()],"center":center,"extent":extent},
        "normalization":{"uniform_scale":scale,"position":object.position,"maximum_extent":2.0,"ground_y":ground_y},
        "vertices":mesh.vertices.len(),"triangles":mesh.indices.len()/3,"submeshes":mesh.submeshes.len(),
        "normal_statistics":{"enabled":!assets.normal_statistics.is_empty(),"chains":assets.normal_statistics.len(),
            "logical_bytes":assets.normal_statistics.iter().map(|s|s.chain.logical_bytes().unwrap()).sum::<u64>()},
        "materials":assets.materials.iter().map(|m|json!({"key":m.key,"label":m.label,"surface":m.surface,"five_slots":m.textures})).collect::<Vec<_>>(),
        "images":assets.textures.iter().map(|t|json!({"key":t.key,"srgb":t.srgb,"mip_provenance":t.mip_provenance,
            "mip_count":t.mips.len(),"mips":t.mips.iter().map(|m|json!({"width":m.width,"height":m.height,"rgba8_bytes":m.rgba8.len()})).collect::<Vec<_>>()})).collect::<Vec<_>>()
    });
    Ok(PreparedModel {
        assets,
        object,
        ground_y,
        report,
    })
}

impl PreparedModel {
    /// 中性地面沿原生展示合同放在真实最低点下2cm；空间单位始终m。
    pub fn objects(&self) -> Vec<CanvasSceneObject> {
        let mut floor = CanvasSceneObject::new("showcase-floor", CanvasSceneShape::Plane);
        floor.position = [0.0, self.ground_y, 0.0];
        floor.scale = [10.0, 1.0, 10.0];
        floor.material.inline_surface.base_color = [0.07, 0.07, 0.07, 1.0];
        floor.material.inline_surface.roughness = 0.85;
        vec![self.object.clone(), floor]
    }
}

/// 只投影真实f32顶点到f64 Owner；不降精度、不分配另一份顶点数组。
fn bounds(mesh: &RenderMeshAsset) -> Result<Box3<f64>, String> {
    let point = |v: &RenderMeshVertex| {
        Point3::new(
            f64::from(v.position[0]),
            f64::from(v.position[1]),
            f64::from(v.position[2]),
        )
    };
    let first = mesh.vertices.first().ok_or("真实PBR模型没有顶点")?;
    let mut bounds = Box3::new(point(first), point(first));
    for vertex in mesh.vertices.iter() {
        if vertex.position.iter().any(|v| !v.is_finite()) {
            return Err("真实PBR模型顶点包含非有限坐标".into());
        }
        bounds.expand_to_include(&point(vertex));
    }
    Ok(bounds)
}
