//! 真实Cook→发布→移除作者及缓存后的Reader，不把CPU往返当生产Host或产品完成。
use super::*;
mod multiple_libraries;
use crate::{AssetId, ImportPipeline, ImportedSourceProof};

const NATIVE: &str = "@group(0) @binding(0) var<storage,read_write> output:array<u32>; @compute @workgroup_size(8) fn main(@builtin(global_invocation_id) i:vec3<u32>){output[i.x]=i.x;}";

fn published(extension: &str) -> (Vec<u8>, ImportedSourceProof, [u8; 32]) {
    let temporary = tempfile::tempdir().unwrap();
    let relative = format!("kernel.{extension}");
    let path = temporary.path().join(&relative);
    let source = if extension == "xsl" {
        include_str!("../../../xor-xsl/src/python/lowering/tests/module/kernel.xsl")
    } else {
        NATIVE
    };
    std::fs::write(&path, source).unwrap();
    let pipeline = ImportPipeline::new()
        .with_metadata_root(temporary.path())
        .unwrap();
    let cooked = pipeline
        .cook_shader_module(
            &path,
            &ModuleCompileRequest {
                asset_id: AssetId::from_virtual_path(&relative),
                target: ShaderModuleTarget::baseline(),
                limits: ShaderModuleLimits::default(),
            },
        )
        .unwrap();
    let bytes = cooked.to_published_bytes().unwrap();
    let proof = cooked.report().source_proof().clone();
    let digest = cooked.report().digest();
    drop((cooked, pipeline));
    temporary.close().unwrap();
    (bytes, proof, digest)
}

#[test]
fn both_module_languages_load_without_authors_or_cook_cache_and_preserve_success_identity() {
    for extension in ["wgsl", "xsl"] {
        let (bytes, proof, digest) = published(extension);
        let restored =
            CookedShaderModule::from_published_bytes(&bytes, Default::default()).unwrap();
        assert_eq!(restored.report().source_proof(), &proof);
        assert_eq!(restored.report().digest(), digest);
        assert_eq!(restored.report().version().get(), 1);
        assert_eq!(
            restored.report().asset_id(),
            AssetId::from_virtual_path(&format!("kernel.{extension}"))
        );
        assert_eq!(
            restored.report().language().as_str(),
            if extension == "xsl" { "python" } else { "wgsl" }
        );
        assert!(restored.wgsl().contains("@compute"));
        assert_eq!(restored.to_published_bytes().unwrap(), bytes);
    }
}

#[test]
fn published_reader_rejects_old_version_truncation_trailing_bytes_and_stale_compiler_or_digest() {
    let (bytes, _, _) = published("wgsl");
    let mut old = bytes.clone();
    old[7] = b'0';
    assert!(
        CookedShaderModule::from_published_bytes(&old, Default::default())
            .unwrap_err()
            .to_string()
            .contains("版本")
    );
    assert!(CookedShaderModule::from_published_bytes(&bytes[..15], Default::default()).is_err());
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(CookedShaderModule::from_published_bytes(&trailing, Default::default()).is_err());
    let metadata_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let mut compiler = bytes.clone();
    compiler[16 + metadata_len + 17] ^= 1;
    assert!(
        CookedShaderModule::from_published_bytes(&compiler, Default::default())
            .unwrap_err()
            .to_string()
            .contains("编译器身份")
    );
    let mut digest = bytes.clone();
    digest[16 + metadata_len + 49] ^= 1;
    assert!(
        CookedShaderModule::from_published_bytes(&digest, Default::default())
            .unwrap_err()
            .to_string()
            .contains("语义摘要")
    );
    assert!(CookedShaderModule::from_published_bytes(&bytes, Default::default()).is_ok());
}

fn identity_change(bytes: &[u8], change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let length = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let mut identity: serde_json::Value = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
    change(&mut identity);
    let identity = serde_json::to_vec(&identity).unwrap();
    let mut result = bytes[..8].to_vec();
    result.extend_from_slice(&(identity.len() as u32).to_le_bytes());
    result.extend_from_slice(&bytes[12..16]);
    result.extend_from_slice(&identity);
    result.extend_from_slice(&bytes[16 + length..]);
    result
}

#[test]
fn publication_identity_uses_original_proof_shape_owner_and_cannot_fake_success_or_language() {
    let (bytes, _, _) = published("wgsl");
    let invalid = [
        identity_change(&bytes, |v| v["version"] = serde_json::json!(0)),
        identity_change(&bytes, |v| v["asset_id"] = serde_json::json!(0)),
        identity_change(&bytes, |v| {
            v["source_proof"]["main"]["project_path"] = serde_json::json!("../outside.wgsl")
        }),
        identity_change(&bytes, |v| {
            v["source_proof"]["main"]["project_path"] = serde_json::json!("kernel.xsl")
        }),
        identity_change(&bytes, |v| {
            v["source_proof"]["main"]["bytes"] = serde_json::json!(u64::MAX)
        }),
        identity_change(&bytes, |v| v["extra"] = serde_json::json!(true)),
    ];
    for value in invalid {
        assert!(CookedShaderModule::from_published_bytes(&value, Default::default()).is_err());
    }
}

#[test]
fn source_free_reader_still_enforces_actual_core_limits_and_preserves_prior_valid_bytes() {
    let (bytes, _, _) = published("wgsl");
    let before = bytes.clone();
    assert!(
        CookedShaderModule::from_published_bytes(
            &bytes,
            ShaderModuleLimits {
                max_source_bytes: 1,
                ..Default::default()
            }
        )
        .is_err()
    );
    assert_eq!(bytes, before);
    assert!(CookedShaderModule::from_published_bytes(&bytes, Default::default()).is_ok());
}

#[test]
fn linked_wgsl_library_uses_original_cook_revisions_and_offsource_envelope() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let main = root.join("consumer.wgsl");
    let library = root.join("library.wgsl");
    std::fs::write(&main, "@group(0) @binding(0) var<storage,read_write> output:array<u32>; fn import_adjust(v:u32)->u32 { return v + 99u; } @compute @workgroup_size(1) fn main() { output[0]=import_adjust(11u); }").unwrap();
    let raw_library = "fn adjust(v:u32)->u32 { return v + 7u; }";
    std::fs::write(&library, raw_library).unwrap();
    let pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    let request = ModuleCompileRequest {
        asset_id: AssetId::from_virtual_path("consumer.wgsl"),
        target: ShaderModuleTarget::baseline(),
        limits: Default::default(),
    };
    let id = AssetId::from_virtual_path("library.wgsl");
    let recipe = ModuleLibraryRecipe {
        library_asset_id: id,
        entry: "main".into(),
        exports: vec!["adjust".into()],
        bindings: vec![ModuleLibraryBinding {
            placeholder: "import_adjust".into(),
            export: "adjust".into(),
        }],
    };
    let cook =
        || pipeline.cook_shader_module_linked(&main, &request, recipe.clone(), library.clone());
    let first = cook().unwrap();
    let first_report = first.report();
    assert_eq!(first_report.linked_library().unwrap().library_asset_id, id);
    assert_eq!(
        first_report.source_proof().external[0].project_path,
        "library.wgsl"
    );
    assert!(!first.wgsl().contains("99"));
    let bytes = first.to_published_bytes().unwrap();

    assert_eq!(cook().unwrap().report().version(), first_report.version());
    std::fs::write(&library, raw_library.replace("7u", "9u")).unwrap();
    let next = cook().unwrap();
    assert_eq!(
        next.report().version().get(),
        first_report.version().get() + 1
    );
    assert_ne!(next.report().digest(), first_report.digest());
    std::fs::write(&library, "fn undeclared()->u32 { return 0u; }").unwrap();
    assert!(cook().is_err());
    assert_eq!(
        pipeline.get_version(&request.asset_id),
        Some(next.report().version())
    );

    drop(pipeline);
    temp.close().unwrap();
    let restored = CookedShaderModule::from_published_bytes(&bytes, Default::default()).unwrap();
    assert_eq!(
        restored.report().linked_library(),
        first_report.linked_library()
    );
    assert_eq!(
        restored.report().source_proof(),
        first_report.source_proof()
    );
    assert_eq!(restored.to_published_bytes().unwrap(), bytes);
    for tampered in [
        identity_change(&bytes, |v| {
            v["linked_library"]["entry"] = serde_json::json!("wrong")
        }),
        identity_change(&bytes, |v| {
            v["source_proof"]["external"] = serde_json::json!([])
        }),
        identity_change(&bytes, |v| {
            v.as_object_mut().unwrap().remove("linked_library");
        }),
    ] {
        assert!(CookedShaderModule::from_published_bytes(&tampered, Default::default()).is_err());
    }
}
