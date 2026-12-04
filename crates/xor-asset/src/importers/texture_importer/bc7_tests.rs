use super::*;
#[test]
fn explicit_bc7_without_encoder_or_undefined_quality_rejects_before_source_io() {
    let importer = TextureImporter::new();
    let mut settings = TextureImportSettings {
        format: TextureFormat::Bc7,
        ..Default::default()
    };
    let absent = Path::new("unread-source-does-not-exist.png");
    assert!(importer
        .load_payload(absent, &settings)
        .unwrap_err()
        .to_string()
        .contains("编码器"));
    settings.compression_quality = 90;
    assert!(importer
        .load_payload(absent, &settings)
        .unwrap_err()
        .to_string()
        .contains("quality=80"));
    assert!(TexturePayload::new(false, 1, 1, vec![vec![0; 4], vec![0; 4]]).is_err());
}
