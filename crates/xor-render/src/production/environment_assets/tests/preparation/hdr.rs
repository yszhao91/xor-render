//! 自有2×1真实RGBE文件刻意触发half下溢与tie，EXPOSURE仅作为元数据保留。
use super::*;

#[test]
fn real_hdr_nonexact_radiance_uses_importer_and_preserves_exposure_semantics() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/production/environment_assets/tests/fixtures/e38-tiny-nonexact.hdr");
    let input =
        EnvironmentImporter::load_payload(&path, &Default::default(), &Default::default()).unwrap();
    let tiny = 2.0_f32.powi(-25);
    let expected = [
        [tiny, 3.0 * tiny, 5.0 * tiny, 1.0],
        [5.0 * tiny, 3.0 * tiny, tiny, 1.0],
    ];
    for (actual, expected) in input.rgba32f().iter().zip(expected) {
        assert_eq!(actual.map(f32::to_bits), expected.map(f32::to_bits));
    }
    assert_eq!((input.width(), input.height()), (2, 1));
    assert_eq!(input.metadata().exposure_values(), [0.5, 6.0]);
    assert_eq!(input.metadata().exposure_encoded(), ["0.5", "6"]);
    assert_eq!(input.metadata().exposure_product(), 3.0);
    let codes = [0_u16, 2, 2, 0x3c00, 2, 2, 0, 0x3c00];
    let bytes: Vec<_> = codes.into_iter().flat_map(u16::to_le_bytes).collect();
    for asset in support::all_variants(&input) {
        support::bytes_equal(asset.rgba16f_le(), &bytes);
        let stats = asset.quantization();
        assert_eq!(
            (
                stats.rgb_sample_count,
                stats.nonzero_rgb_samples,
                stats.underflow_rgb_samples
            ),
            (6, 6, 2)
        );
        assert_eq!(stats.max_absolute_error.to_bits(), tiny.to_bits());
        assert_eq!(stats.max_relative_error.to_bits(), 1.0_f32.to_bits());
        assert_eq!(
            stats.rms_absolute_error.to_bits(),
            f64::from(tiny).to_bits()
        );
    }
}
