//! 真PngSuite原源进入唯一TextureImporter；预算失败不得发布原版本/元数据。
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use xor_asset::{
    AssetId, AssetImporter, ImportOptions, ImportPipeline, TextureImportSettings, TextureImporter,
    TextureMipBuildLimits, TexturePayload,
};

const SOURCE: &[u8] = include_bytes!("fixtures/raster/pngsuite/basn6a16.png");

fn project() -> tempfile::TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/.test-runs");
    std::fs::create_dir_all(&root).unwrap();
    tempfile::Builder::new()
        .prefix("raster-budget-")
        .tempdir_in(root)
        .unwrap()
}
fn source(root: &Path) -> PathBuf {
    let path = root.join("Assets/Textures/Survey.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, SOURCE).unwrap();
    let original = image::open(&path).expect("原独立PngSuite必须先可由现有decoder读取");
    assert_eq!((original.width(), original.height()), (32, 32));
    assert_eq!(original.color(), image::ColorType::Rgba16);
    path
}
fn settings() -> TextureImportSettings {
    TextureImportSettings {
        generate_mipmaps: false,
        ..Default::default()
    }
}
fn limits(decoded: u64, working: u64) -> TextureMipBuildLimits {
    TextureMipBuildLimits {
        max_decoded_bytes: decoded,
        max_working_bytes: working,
    }
}

#[test]
fn raster_legacy_native_plus_rgba_precedes_downsize() {
    let root = project();
    let path = source(root.path());
    let original = std::fs::read(&path).unwrap();
    // native=32*32*4*2，to_rgba8另存32*32*4；缩到1px之前需12,288B。
    let importer = TextureImporter::new().with_mip_build_limits(limits(12_287, 1 << 20));
    let config = TextureImportSettings {
        max_size: 1,
        ..settings()
    };
    let error = importer
        .load_payload(&path, &config)
        .expect_err("不能因结果只1px就跳过原源联合decoded预算");
    assert!(error.to_string().contains("decoded"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let admitted = TextureImporter::new()
        .with_mip_build_limits(limits(12_288, 1 << 20))
        .load_payload(&path, &config)
        .expect("同一原源准确联合decoded边界应准入");
    assert_eq!((admitted.mips[0].width, admitted.mips[0].height), (1, 1));
}

#[test]
fn raster_legacy_working_limit_precedes_allocating_full_mip_chain() {
    let root = project();
    let path = source(root.path());
    // decoder原native可装入，但native+RGBA和原Lanczos/成品/目录超过working。
    for working in [12_000, 0] {
        let importer = TextureImporter::new().with_mip_build_limits(limits(1 << 20, working));
        assert!(
            importer.load_payload(&path, &Default::default()).is_err(),
            "原working={working}不能在Legacy首导失效"
        );
    }
    assert_eq!(std::fs::read(path).unwrap(), SOURCE);
}

#[test]
fn raster_legacy_success_retains_original_conversion_wire_and_srgb() {
    let root = project();
    let path = source(root.path());
    // 这是原版本算法不变的对照，不声称独立ICC/色彩正确性oracle。
    let reference = image::open(&path).unwrap().to_rgba8().into_raw();
    let importer = TextureImporter::new().with_mip_build_limits(limits(1 << 20, 1 << 20));
    let config = settings();
    let actual = importer.load_payload(&path, &config).unwrap();
    let expected = TexturePayload::new(true, 32, 32, vec![reference]).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(actual.encode().unwrap(), expected.encode().unwrap());
    assert!(actual.mip_provenance.is_none());
    assert!(actual.cooked_bc7.is_none());
    assert!(actual.normal_statistics.is_none());

    let mut options = ImportOptions::default();
    options
        .metadata
        .insert("generate_mipmaps".into(), "false".into());
    let (wire, dependencies) = importer.import(&path, &options).unwrap();
    assert_eq!(wire, expected.encode().unwrap());
    assert!(dependencies.is_empty());
}

#[test]
fn raster_legacy_rejection_preserves_original_pipeline_version_and_receipt() {
    let root = project();
    let path = source(root.path());
    let id = AssetId::from_u64(505);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    let config = TextureImportSettings {
        max_size: 1,
        ..settings()
    };
    pipeline.register_importer(Arc::new(
        TextureImporter::new().with_settings(config.clone()),
    ));
    let options = ImportOptions {
        force_reimport: true,
        ..Default::default()
    };
    let first = pipeline.import_as(id, &path, &options).unwrap();
    assert_eq!(
        TexturePayload::decode(&first.data).unwrap().mips[0].width,
        1
    );
    let receipt = root.path().join(".xor/import-metadata.json");
    let bytes = std::fs::read(&receipt).unwrap();
    let dependencies = pipeline.dependency_snapshot();

    pipeline.register_importer(Arc::new(
        TextureImporter::new()
            .with_settings(config)
            .with_mip_build_limits(limits(12_287, 1 << 20)),
    ));
    let error = pipeline
        .import_as(id, &path, &options)
        .expect_err("实际首源导入应在版本/依赖/元数据发布前拒绝超预算");
    assert!(error.to_string().contains("decoded"), "{error}");
    assert_eq!(pipeline.get_version(&id), Some(first.version));
    assert_eq!(pipeline.dependency_snapshot(), dependencies);
    assert_eq!(std::fs::read(&receipt).unwrap(), bytes);
    assert_eq!(std::fs::read(&path).unwrap(), SOURCE);
    // 原持久Store真实重开也读到同一成功版本；不是只比较临时错误字符串。
    let restored = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    assert_eq!(restored.get_version(&id), Some(first.version));
}
