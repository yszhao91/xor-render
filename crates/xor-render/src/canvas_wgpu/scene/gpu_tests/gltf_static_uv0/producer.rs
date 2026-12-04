//! 真实冷Importer/Cook/proof/typed载荷；临时目录只含本合同创建的两个文件。
use super::{fixture as f, *};
use xor_asset::importers::model_importer::decode_model_payload;
use xor_asset::{AssetId, ImportOptions, ImportPipeline};
struct Source(std::path::PathBuf);
impl Drop for Source {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("source.glb"));
        let _ = std::fs::remove_file(self.0.join(".xor/import-metadata.json"));
        let _ = std::fs::remove_dir(self.0.join(".xor"));
        let _ = std::fs::remove_dir(&self.0);
    }
}
pub(super) fn cook() -> ModelData {
    let nonce = web_time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let source =
        Source(std::env::temp_dir().join(format!("xor-e56-{}-{nonce}", std::process::id())));
    std::fs::create_dir(&source.0).unwrap();
    let path = source.0.join("source.glb");
    let bytes = source::glb();
    std::fs::write(&path, &bytes).unwrap();
    let mut pipeline = ImportPipeline::new().with_metadata_root(&source.0).unwrap();
    pipeline.register_importer(Arc::new(ModelImporter::new()));
    let cooked = pipeline
        .cook_as(
            AssetId::from_u64(56000),
            &path,
            &ImportOptions::default(),
            "xor-static-uv0-gpu/1",
            1 << 20,
        )
        .unwrap();
    let model = decode_model_payload(&cooked.data, ModelImportLimits::default()).unwrap();
    assert_eq!(model.selected_scene, Some(0));
    assert_eq!(model.source_material_count, 2);
    assert_eq!(model.meshes.len(), 6);
    assert_eq!(model.materials.len(), 3);
    assert_eq!(model.images.len(), 3);
    assert_eq!(
        model
            .meshes
            .iter()
            .map(|m| m.source.node)
            .collect::<Vec<_>>(),
        [Some(1), Some(1), Some(1), Some(2), Some(2), Some(2)]
    );
    for image in &model.images {
        let expected = golden::mips(image.image as usize);
        assert_eq!(
            image.texture.mip_provenance,
            Some(TextureMipProvenance::v1(golden::recipe(image.image as usize)).unwrap())
        );
        assert_eq!(image.texture.mips.len(), expected.len());
        for (a, b) in image.texture.mips.iter().zip(expected) {
            assert_eq!([a.width, a.height], [b.width, b.height]);
            assert_eq!(a.rgba8.as_ref(), b.rgba8.as_ref());
        }
    }
    super::super::image::save("e56-source", "glb", &bytes);
    super::super::image::save("e56-cook", "model", &cooked.data);
    f::json(
        "e56-cook",
        serde_json::json!({"actual_version":cooked.version.get(),"actual_model_bytes":cooked.data.len(),
        "actual_selected_scene":model.selected_scene,"actual_source_material_count":model.source_material_count,
        "actual_nodes":model.meshes.iter().map(|m|m.source.node).collect::<Vec<_>>(),
        "actual_source_material_indices":model.materials.iter().map(|m|m.source_index).collect::<Vec<_>>(),
        "actual_source_proof":cooked.source_proof,"golden":"handwritten RGBA and integer transform/TBN rows, not importer-derived"}),
    );
    model
}
