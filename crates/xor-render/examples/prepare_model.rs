//! 离线准备原Owner模型payload；没有GPU或另一套导入/材质/序列化实现。
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Write, path::Path};
use xor_asset::import_pipeline::{AssetImporter, ImportOptions};
use xor_asset::importers::model_importer::{
    ModelImportSettings, ModelImporter, ModelTangentPolicy, decode_model_payload,
    encode_model_payload,
};
#[path = "shared/model_payload.rs"]
mod payload;
#[path = "shared/model_preview.rs"]
mod preview;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("用法：prepare_model <原glTF/GLB> <新payload文件>；不覆盖已存在文件".into());
    }
    let settings = ModelImportSettings {
        tangent_policy: ModelTangentPolicy::CompleteGeneratedDegenerate,
        ..Default::default()
    };
    let limits = payload::limits();
    let importer = ModelImporter::new()
        .with_settings(settings)
        .with_limits(limits);
    let requested = ImportOptions::default();
    let options = importer
        .normalize_options(&requested)
        .map_err(|e| e.to_string())?;
    // 原Owner同次捕获主源/外部源、完整导入并编码，不手工拼来源证明。
    let imported = importer
        .import_with_source_proof(Path::new(&args[0]), &options, None)
        .map_err(|e| e.to_string())?;
    let producer = importer
        .cook_artifact_fingerprint(&options)
        .map_err(|e| e.to_string())?;
    let payload = imported.data;
    let decoded = decode_model_payload(&payload, limits).map_err(|e| e.to_string())?;
    if encode_model_payload(&decoded, limits).map_err(|e| e.to_string())? != payload {
        return Err("原Owner模型payload往返不一致，拒绝输出".into());
    }
    let prepared = preview::prepare("studio-model", 1, &decoded)?;
    // 同一映射接真正场景，不只验证字节能解析。
    let objects = prepared.objects();
    let logical_bytes =
        xor_render::production::model_bundle::static_payload_bytes(&prepared.assets)?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&args[1])
        .map_err(|e| e.to_string())?;
    file.write_all(&payload)
        .and_then(|()| file.sync_all())
        .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::json!({"schema":"xor-model-preview-payload/1","status":"prepared",
        "payload_bytes":payload.len(),"payload_sha256":format!("{:x}",Sha256::digest(&payload)),
        "limits":{"payload_bytes":limits.max_output_bytes,"working_bytes":limits.max_working_bytes},
        "profile":"static-uv01-v4","tangent_policy":"CompleteGeneratedDegenerate",
        "source_proof":imported.source_proof,"normalized_options":options,
        "cook_artifact_fingerprint":producer.map(|bytes|bytes.iter().map(|b|format!("{b:02x}")).collect::<String>()),
        "cache_record_created":false,
        "objects":objects.len(),"logical_asset_bytes":logical_bytes,"model":prepared.report})
    );
    Ok(())
}
