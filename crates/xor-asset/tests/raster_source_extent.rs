//! 同一原Importer与Pipeline；不以新私有API编译红充当Before。
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use xor_asset::{
    AssetId, ImportOptions, ImportPipeline, TextureImportSettings, TextureImporter,
    TextureMipBuildLimits, TexturePayload,
};

fn project() -> tempfile::TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/.test-runs");
    std::fs::create_dir_all(&root).unwrap();
    tempfile::Builder::new()
        .prefix("raster-source-extent-")
        .tempdir_in(root)
        .unwrap()
}

// 原image JPEG encoder生成1px合法输入；尾部padding只用于区分S与解码尺寸。
fn source(root: &Path) -> PathBuf {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
        .encode(&[24, 48, 96], 1, 1, image::ExtendedColorType::Rgb8)
        .unwrap();
    assert!(bytes.len() < 65_536);
    bytes.resize(65_536, 0);
    let path = root.join("Assets/Textures/OnePixel.jpg");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    // 原真正decoder先确认相同输入有效；不是伪造JPEG错误头。
    let decoded = image::open(&path).expect("原JPEG decoder必须先能读这个独立输入");
    assert_eq!((decoded.width(), decoded.height()), (1, 1));
    path
}

fn config() -> TextureImportSettings {
    TextureImportSettings {
        generate_mipmaps: false,
        ..Default::default()
    }
}
fn importer(working: u64) -> TextureImporter {
    TextureImporter::new()
        .with_settings(config())
        .with_mip_build_limits(TextureMipBuildLimits {
            max_decoded_bytes: 1 << 20,
            max_working_bytes: working,
        })
}

#[test]
fn jpeg_compressed_source_is_rejected_before_decoder_construction() {
    let root = project();
    let path = source(root.path());
    let source = std::fs::read(&path).unwrap();
    let error = importer(16_384).load_payload(&path, &config()).unwrap_err();
    assert!(
        error.to_string().contains("压缩源超过working"),
        "已超限S必须先于JPEG read_to_end拒绝，不能以事后joint失败代替：{error}"
    );
    assert_eq!(std::fs::read(path).unwrap(), source);
}

#[test]
fn bounded_jpeg_source_keeps_original_conversion_wire_and_settings() {
    let root = project();
    let path = source(root.path());
    let reference = image::open(&path).unwrap().to_rgba8().into_raw();
    let expected = TexturePayload::new(true, 1, 1, vec![reference]).unwrap();
    let actual = importer(1 << 20).load_payload(&path, &config()).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(actual.encode().unwrap(), expected.encode().unwrap());
    assert!(actual.mip_provenance.is_none());
    assert!(actual.cooked_bc7.is_none());
    assert!(actual.normal_statistics.is_none());
}

#[test]
fn rejected_jpeg_source_preserves_original_pipeline_metadata_version_and_bytes() {
    let root = project();
    let path = source(root.path());
    let source = std::fs::read(&path).unwrap();
    let id = AssetId::from_u64(506);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(importer(1 << 20)));
    let options = ImportOptions {
        force_reimport: true,
        ..Default::default()
    };
    let first = pipeline.import_as(id, &path, &options).unwrap();
    let receipt = root.path().join(".xor/import-metadata.json");
    let bytes = std::fs::read(&receipt).unwrap();
    let deps = pipeline.dependency_snapshot();
    pipeline.register_importer(Arc::new(importer(16_384)));
    assert!(pipeline.import_as(id, &path, &options).is_err());
    assert_eq!(pipeline.get_version(&id), Some(first.version));
    assert_eq!(pipeline.dependency_snapshot(), deps);
    assert_eq!(std::fs::read(&receipt).unwrap(), bytes);
    assert_eq!(std::fs::read(&path).unwrap(), source);
    let restored = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    assert_eq!(restored.get_version(&id), Some(first.version));
    assert_eq!(
        TexturePayload::decode(&first.data).unwrap().mips[0].width,
        1
    );
}
