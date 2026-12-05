//! 原静态/动态图的冷导入；展示位姿与资产映射归共用示例投影。
use serde_json::json;
use std::{path::Path, time::Instant};
use xor_asset::importers::model_importer::{
    ModelImportSettings, ModelImporter, ModelTangentPolicy,
};
#[path = "../shared/model_preview.rs"]
mod preview;
pub(super) use preview::PreparedModel;

/// 原Importer保作者数据；统计/动态配方仍显式选择，不改默认来源身份。
pub(super) fn load(path: &Path, statistics: bool, dynamic: bool) -> Result<PreparedModel, String> {
    let started = Instant::now();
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
    let import_cpu_ms = started.elapsed().as_secs_f64() * 1000.0;
    let mut prepared = preview::prepare("pbr-model", 1, &model)?;
    prepared.report["source_path"] = json!(path.to_string_lossy());
    prepared.report["importer"] = json!("ModelImporter");
    prepared.report["model_profile"] = json!(if settings.dynamic {
        "skinned-uv01-v1"
    } else {
        "static-uv01-v4"
    });
    prepared.report["import_cpu_ms"] = json!(import_cpu_ms);
    prepared.report["texture_max_size"] = json!(settings.texture_max_size);
    prepared.report["tangent_policy"] = json!(settings.tangent_policy);
    prepared.report["normal_statistics"]["enabled"] = json!(statistics);
    Ok(prepared)
}
