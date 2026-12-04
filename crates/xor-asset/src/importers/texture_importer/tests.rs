use super::*;
use crate::AssetImporter;
use tempfile::TempDir;

fn create_test_image(path: &Path) {
    image::RgbaImage::from_fn(4, 4, |_, _| image::Rgba([255, 0, 0, 255]))
        .save(path)
        .expect("test image");
}

#[test]
fn importer_extensions_and_defaults_are_stable() {
    let importer = TextureImporter::new();
    assert_eq!(importer.extensions().len(), 6);
    assert!(importer.extensions().contains(&"png"));
    assert!(!importer.extensions().contains(&"hdr"));
    assert!(!importer.extensions().contains(&"exr"));
    let settings = TextureImportSettings::default();
    assert_eq!(settings.format, TextureFormat::Rgba8);
    assert!(settings.generate_mipmaps);
    assert!(settings.srgb);
}

#[test]
fn custom_settings_are_retained() {
    let importer = TextureImporter::new().with_settings(TextureImportSettings {
        format: TextureFormat::Bc7,
        generate_mipmaps: false,
        srgb: false,
        max_size: 2_048,
        compression_quality: 90,
        mip_recipe: TextureMipRecipe::LegacyBytes,
        normal_statistics: TextureNormalStatistics::Disabled,
    });
    assert_eq!(importer.default_settings.format, TextureFormat::Bc7);
    assert!(!importer.default_settings.generate_mipmaps);
}

#[test]
fn import_returns_versioned_texture_payload() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("test.png");
    create_test_image(&path);
    let (data, dependencies) = TextureImporter::new()
        .import(&path, &ImportOptions::default())
        .expect("import");
    let payload = TexturePayload::decode(&data).expect("decode payload");
    assert_eq!((payload.mips[0].width, payload.mips[0].height), (4, 4));
    assert!(payload.mips.len() > 1);
    assert!(dependencies.is_empty());
}

#[test]
fn resize_and_mip_chain_have_expected_extents() {
    let importer = TextureImporter::new();
    let (resized, width, height) = importer.resize_if_needed(vec![255; 8 * 8 * 4], 8, 8, 4);
    assert_eq!((width, height, resized.len()), (4, 4, 4 * 4 * 4));
    let unchanged = vec![255; 4 * 4 * 4];
    assert_eq!(
        importer.resize_if_needed(unchanged.clone(), 4, 4, 8).0,
        unchanged
    );
    let mipmaps = importer.generate_mipmaps(&vec![255; 8 * 8 * 4], 8, 8);
    assert_eq!(
        mipmaps.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![256, 64, 16, 4]
    );
}

#[test]
fn unsupported_encoded_formats_fail_explicitly() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("test.png");
    create_test_image(&path);
    let mut options = ImportOptions::default();
    options.metadata.insert("format".into(), "rgba16".into());
    assert!(TextureImporter::new().import(&path, &options).is_err());
}

#[test]
fn max_size_and_common_ldr_formats_import() {
    let directory = TempDir::new().expect("temporary directory");
    let png = directory.path().join("large.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255]))
        .save(&png)
        .expect("png");
    let mut options = ImportOptions::default();
    options.metadata.insert("max_size".into(), "4".into());
    let (bytes, _) = TextureImporter::new()
        .import(&png, &options)
        .expect("scaled import");
    assert_eq!(
        TexturePayload::decode(&bytes).expect("payload").mips[0].width,
        4
    );

    for extension in ["jpg", "bmp"] {
        let path = directory.path().join(format!("test.{extension}"));
        image::RgbImage::from_pixel(4, 4, image::Rgb([0, 255, 0]))
            .save(&path)
            .expect("ldr image");
        assert!(TextureImporter::new()
            .import(&path, &ImportOptions::default())
            .is_ok());
    }
}

#[test]
fn hdr_and_exr_are_explicitly_rejected_before_rgba8_conversion() {
    let directory = TempDir::new().unwrap();
    let hdr = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/environment/radiance-values.hdr"
    ));
    for extension in ["hdr", "HDR", "exr", "EXR"] {
        let path = directory.path().join(format!("environment.{extension}"));
        std::fs::write(&path, hdr).unwrap();
        let error = TextureImporter::new()
            .load_payload(&path, &Default::default())
            .unwrap_err();
        assert!(error.to_string().contains("EnvironmentImporter"));
    }
}
