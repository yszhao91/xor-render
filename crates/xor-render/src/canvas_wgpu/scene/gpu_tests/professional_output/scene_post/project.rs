//! 原XMT Writer及ImportPipeline实际Cook；验收作者/Proof保留在显式examples目录。
use super::*;
use crate::production::{material_from_payload_with_ready_program, ImportedRenderMaterial};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use xor_asset::{AssetId, ImportPipeline, MaterialDomain, MaterialPayload, MaterialProgramSource};
static NEXT: AtomicU64 = AtomicU64::new(0);
pub(super) struct Project {
    pub root: PathBuf,
    pub post: RenderMaterialAsset,
    pub surface: RenderMaterialAsset,
    pub language: &'static str,
}
impl Project {
    pub fn new(python: bool) -> Self {
        let base = PathBuf::from(
            std::env::var_os("XOR_ACCEPTANCE_EXAMPLES_DIR")
                .expect("GPU验收必须显式指定真实examples目录"),
        );
        assert!(base.is_dir());
        let language = if python { "python" } else { "native" };
        let root = base.join(format!(
            "xsl-scene-post-gpu-{}-{}-{language}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("Assets")).unwrap();
        let path = if python {
            "Assets/post.xsl"
        } else {
            "Assets/post.wgsl"
        };
        let source = if python {
            include_str!("../../../../../../../xor-asset/src/material_post_process/tests/post.xsl")
        } else {
            include_str!("../../../../../../../xor-asset/src/material_post_process/tests/post.wgsl")
        };
        fs::write(root.join(path), source).unwrap();
        fs::write(
            root.join("Assets/surface.xsl"),
            "def material():\n    return surface(emissive=vec3(0.25,0.5,0.75),roughness=0.5)\n",
        )
        .unwrap();
        let mut pipeline = ImportPipeline::new().with_metadata_root(&root).unwrap();
        pipeline.register_importer(Arc::new(xor_asset::MaterialImporter::new()));
        let post = cook(
            &pipeline,
            &root,
            "post",
            MaterialPayload {
                domain: MaterialDomain::PostProcess,
                program: Some(MaterialProgramSource::Module {
                    path: path.into(),
                    vertex_entry: "vs".into(),
                    fragment_entry: "fs".into(),
                    target_naga_bits: 0,
                }),
                ..Default::default()
            },
        );
        let surface = cook(
            &pipeline,
            &root,
            "surface",
            MaterialPayload {
                parameters: xor_asset::MaterialParameterPayload {
                    emissive_strength: Some(1.0),
                    unlit: Some(true),
                    base_color: Some([0.0, 0.0, 0.0, 1.0]),
                    ..Default::default()
                },
                program: Some(MaterialProgramSource::Xsl {
                    path: "Assets/surface.xsl".into(),
                }),
                ..Default::default()
            },
        );
        fs::write(root.join("acceptance-source.json"),serde_json::to_vec_pretty(&json!({"purpose":"real GPU asset fixture, not normalApp acceptance","language":language,"source_sha256":sha(source.as_bytes()),"post_key":post.key,"surface_key":surface.key,"post_digest":post.program.as_ref().unwrap().digest()})).unwrap()).unwrap();
        Self {
            root,
            post,
            surface,
            language,
        }
    }
    pub fn record(&self, name: &str, value: Value) {
        let path = self.root.join(format!("{name}.json"));
        assert!(!path.exists());
        fs::write(path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    }
}
pub(super) fn cook(
    pipeline: &ImportPipeline,
    root: &std::path::Path,
    name: &str,
    author: MaterialPayload,
) -> RenderMaterialAsset {
    let path = root.join(format!("Assets/{name}.xmt"));
    fs::write(
        &path,
        author.to_source_string(AssetId::from_virtual_path).unwrap(),
    )
    .unwrap();
    let result = pipeline.import(&path, &Default::default()).unwrap();
    let payload: MaterialPayload = serde_json::from_slice(&result.data).unwrap();
    let ready = payload
        .compile_ready_program(
            path.to_str().unwrap(),
            Some((
                result.asset_id,
                result.version,
                result.source_proof.as_ref().unwrap(),
            )),
        )
        .unwrap();
    fs::write(
        root.join(format!("proof-{name}.json")),
        serde_json::to_vec_pretty(&result.source_proof).unwrap(),
    )
    .unwrap();
    let ImportedRenderMaterial::Material(value) = material_from_payload_with_ready_program(
        format!("asset:{:016x}", result.asset_id.as_u64()),
        result.version.get(),
        &payload,
        str::to_string,
        ready,
    )
    .unwrap() else {
        panic!()
    };
    value
}
pub(super) fn sha(bytes: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}
