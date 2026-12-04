//! 原静态或动态模型到生产资产；只归一化整体位姿，不改作者几何、材质和mip。
use serde_json::{json, Value};
use std::{path::Path, time::Instant};
use xor_asset::importers::model_importer::{
    ModelImportSettings, ModelImporter, ModelTangentPolicy,
};
use xor_render::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    production::{
        model_bundle::assets_from_model, validate_render_scene_assets, RenderAssetSnapshot,
        RenderMeshAsset,
    },
};

const MODEL_KEY: &str = "pbr-model";
const REVISION: u64 = 1;

/// 宿主随后装配相机/照明；地面高度来自已烘焙模型的真实包围盒。
pub(super) struct PreparedModel {
    pub assets: RenderAssetSnapshot,
    pub object: CanvasSceneObject,
    pub ground_y: f32,
    pub report: Value,
}

/// 同一次公开Importer处理图片用途、完整mip和node变换；任何失败都不能退化为基础体。
pub(super) fn load(path: &Path, statistics: bool, dynamic: bool) -> Result<PreparedModel, String> {
    let import_started = Instant::now();
    // 显式生产策略保留退化UV几何；每基元补全计数公开，不冒充作者切线。
    let settings = ModelImportSettings {
        dynamic,
        tangent_policy: ModelTangentPolicy::CompleteGeneratedDegenerate,
        normal_statistics: if statistics {
            xor_asset::TextureNormalStatistics::MomentsV1
        } else {
            xor_asset::TextureNormalStatistics::Disabled
        },
        ..Default::default()
    };
    let model = ModelImporter::new()
        .load_model(path, &settings)
        .map_err(|error| format!("真实PBR模型导入失败（{}）：{error}", path.display()))?;
    let import_cpu_ms = import_started.elapsed().as_secs_f64() * 1000.0;
    let assets = assets_from_model(MODEL_KEY, REVISION, &model)
        .map_err(|error| format!("PBR模型几何映射失败：{error}"))?;
    let (minimum, maximum) = bounds(&assets.meshes[0])?;
    let extent: [f64; 3] = std::array::from_fn(|axis| maximum[axis] - minimum[axis]);
    let center: [f64; 3] = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let max_extent = extent.into_iter().fold(0.0_f64, f64::max);
    if !max_extent.is_finite() || max_extent <= 0.0 {
        return Err("真实PBR模型包围盒没有非零有限尺寸".into());
    }
    let scale = (2.0 / max_extent) as f32;
    if !scale.is_finite() || scale <= 0.0 {
        return Err("真实PBR模型等比展示缩放不可表示".into());
    }
    let mut object = CanvasSceneObject::new("pbr-model", CanvasSceneShape::Plane);
    object.mesh_asset = Some(MODEL_KEY.into());
    object.scale = [scale; 3];
    object.position = center.map(|value| (-value * f64::from(scale)) as f32);
    if object.position.iter().any(|value| !value.is_finite()) {
        return Err("真实PBR模型居中位移不可表示".into());
    }
    // slots保持空，逐submesh消费导入的default_material；不能用空字符串覆盖成inline。
    let ground_y = (-extent[1] * f64::from(scale) * 0.5 - 0.02) as f32;
    // 原包闭包只支持材质/几何；真实HDR由宿主随后加入，并交实际GPU环境计划准入。
    validate_render_scene_assets(
        &CanvasSceneSnapshot {
            objects: vec![object.clone()],
            ..Default::default()
        },
        &assets,
    )
    .map_err(|error| format!("PBR模型实际材质引用验证失败：{error}"))?;
    let mesh = &assets.meshes[0];
    let report = json!({
        "source_path": path.to_string_lossy(),
        "importer": "ModelImporter",
        "model_profile": if settings.dynamic { "skinned-uv01-v1" } else { "static-uv01-v4" },
        "import_cpu_ms": import_cpu_ms,
        "texture_max_size": settings.texture_max_size,
        "normal_statistics": {"enabled":statistics, "chains":assets.normal_statistics.len(),
            "logical_bytes":assets.normal_statistics.iter().map(|s| s.chain.logical_bytes().unwrap()).sum::<u64>()},
        "selected_scene": model.selected_scene,
        "source_kind": model.source_kind,
        "source_material_count": model.source_material_count,
        "source_primitives": model.meshes.iter().map(|m| m.source).collect::<Vec<_>>(),
        "tangent_policy": settings.tangent_policy,
        "tangent_diagnostics": model.meshes.iter().map(|m| json!({
            "source": m.source, "diagnostics": m.tangent_diagnostics,
        })).collect::<Vec<_>>(),
        "bounds": {"minimum": minimum, "maximum": maximum, "center": center, "extent": extent},
        "normalization": {"uniform_scale": scale, "position": object.position,
            "maximum_extent": 2.0, "ground_y": ground_y},
        "vertices": mesh.vertices.len(),
        "triangles": mesh.indices.len() / 3,
        "submeshes": mesh.submeshes.len(),
        "materials": assets.materials.iter().map(|material| json!({
            "key": material.key, "label": material.label, "surface": material.surface,
            "five_slots": material.textures,
        })).collect::<Vec<_>>(),
        "images": assets.textures.iter().map(|texture| json!({
            "key": texture.key, "srgb": texture.srgb,
            "mip_provenance": texture.mip_provenance,
            "mip_count": texture.mips.len(),
            "mips": texture.mips.iter().map(|mip| json!({
                "width": mip.width, "height": mip.height, "rgba8_bytes": mip.rgba8.len(),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    Ok(PreparedModel {
        assets,
        object,
        ground_y,
        report,
    })
}

/// 对作者node已烘焙后的真实顶点求bounds，不套一个预设模型尺寸或二次旋转。
fn bounds(mesh: &RenderMeshAsset) -> Result<([f64; 3], [f64; 3]), String> {
    if mesh.vertices.is_empty() {
        return Err("真实PBR模型没有顶点".into());
    }
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for vertex in mesh.vertices.iter() {
        for (axis, position) in vertex.position.iter().enumerate() {
            let value = f64::from(*position);
            if !value.is_finite() {
                return Err("真实PBR模型顶点包含非有限坐标".into());
            }
            minimum[axis] = minimum[axis].min(value);
            maximum[axis] = maximum[axis].max(value);
        }
    }
    Ok((minimum, maximum))
}
