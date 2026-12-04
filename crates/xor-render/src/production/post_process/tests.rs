//! 原Importer→同material目录→当前包→离源Reader；不直接伪造Ready或反射。
use crate::production::*;
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use xor_asset::{AssetId, MaterialDomain, MaterialPayload, MaterialProgramSource};
const SOURCE: &str =
    include_str!("../../../../xor-asset/src/material_post_process/tests/post.wgsl");
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "xor-post-cpu-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("Assets")).unwrap();
        Self(path)
    }
    fn material(&self) -> RenderMaterialAsset {
        fs::write(self.0.join("Assets/post.wgsl"), SOURCE).unwrap();
        let author = MaterialPayload {
            domain: MaterialDomain::PostProcess,
            program: Some(MaterialProgramSource::Module {
                path: "Assets/post.wgsl".into(),
                vertex_entry: "vs".into(),
                fragment_entry: "fs".into(),
                target_naga_bits: 0,
            }),
            ..Default::default()
        };
        fs::write(
            self.0.join("Assets/post.xmt"),
            author.to_source_string(AssetId::from_virtual_path).unwrap(),
        )
        .unwrap();
        let mut pipeline = xor_asset::ImportPipeline::new()
            .with_metadata_root(&self.0)
            .unwrap();
        pipeline.register_importer(Arc::new(xor_asset::MaterialImporter::new()));
        let output = pipeline
            .import(&self.0.join("Assets/post.xmt"), &Default::default())
            .unwrap();
        let payload: MaterialPayload = serde_json::from_slice(&output.data).unwrap();
        let ready = payload
            .compile_ready_program(
                "Assets/post.xmt",
                Some((
                    output.asset_id,
                    output.version,
                    output.source_proof.as_ref().unwrap(),
                )),
            )
            .unwrap();
        let ImportedRenderMaterial::Material(material) = material_from_payload_with_ready_program(
            format!("asset:{:016x}", output.asset_id.as_u64()),
            output.version.get(),
            &payload,
            str::to_string,
            ready,
        )
        .unwrap() else {
            panic!()
        };
        material
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
#[test]
fn material_package_reloads_post_source_free_without_surface_fallback() {
    let fixture = Fixture::new();
    let material = fixture.material();
    let key = material.key.clone();
    let digest = material.program.as_ref().unwrap().digest();
    let source = RenderAssetSnapshot {
        materials: vec![material],
        ..Default::default()
    };
    let options = RuntimeRenderOptions::default();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&source, &options, limits).unwrap();
    fs::remove_dir_all(fixture.0.join("Assets")).unwrap();
    let restored =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        restored.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(
        restored.stats.decoded_unique_payload_bytes,
        encoded.stats().decoded_unique_payload_bytes
    );
    let program = restored.assets.post_process_material(&key).unwrap();
    assert_eq!(program.digest(), digest);
    assert_eq!(program.vertex_entry(), "vs");
    assert_eq!(program.fragment_entry(), "fs");
    assert!(
        CompiledMaterialLibrary::compile(&restored.assets)
            .get(&key)
            .is_none()
    );
    let again = encode_render_asset_package(&restored.assets, &restored.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    assert!(restored.assets.post_process_material("missing").is_err());
}
#[test]
fn post_cannot_be_a_surface_parent_or_hide_pbr_values() {
    let fixture = Fixture::new();
    let mut material = fixture.material();
    let key = material.key.clone();
    material.surface.roughness = 0.1;
    assert!(material.validate().is_err());
    material.surface = Default::default();
    let mut source = RenderAssetSnapshot {
        materials: vec![material],
        material_instances: vec![RenderMaterialInstanceAsset {
            key: "child".into(),
            label: "child".into(),
            revision: 1,
            parent: key.clone(),
            overrides: Default::default(),
        }],
        ..Default::default()
    };
    let library = CompiledMaterialLibrary::compile(&source);
    assert!(library.get("child").is_none());
    assert!(!library.issues().is_empty());
    source.material_instances.clear();
    let mut scene = crate::canvas_scene::CanvasSceneSnapshot::default();
    scene.environment.post_process_material = Some(key);
    validate_render_scene_assets(&scene, &source).unwrap();
    scene.environment.post_process_material = Some("missing".into());
    assert!(validate_render_scene_assets(&scene, &source).is_err());
}
