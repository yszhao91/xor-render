//! 用明确IEEE half bits与数学误差断言，避免以同pack实现镜像自身。
use super::*;
#[test]
fn half_ties_subnormals_max_value_and_little_endian_stats_are_explicit() {
    let tiny = 2.0_f32.powi(-25);
    let step = 2.0_f32.powi(-11);
    let source = asset(
        1,
        [
            [1.0 + step, 1.0 + 3.0 * step, tiny, 1.0],
            [65504.0, 2.0_f32.powi(-24), 0.0, 1.0],
        ],
    );
    let expected = [0x3c00_u16, 0x3c02, 0, 0x3c00, 0x7bff, 1, 0, 0x3c00];
    assert_eq!(
        source.rgba16f_le(),
        expected
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>()
    );
    let stats = source.quantization();
    assert_eq!(
        (
            stats.rgb_sample_count,
            stats.nonzero_rgb_samples,
            stats.underflow_rgb_samples
        ),
        (6, 5, 1)
    );
    assert_eq!(stats.max_absolute_error, step);
    assert_eq!(stats.max_relative_error, 1.0);
    let rms = ((2.0 * f64::from(step).powi(2) + f64::from(tiny).powi(2)) / 6.0).sqrt();
    assert!((stats.rms_absolute_error - rms).abs() < 1e-15);
}
#[test]
fn real_hdr_fixture_constructs_unscaled_float_and_half_assets() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../xor-asset/tests/fixtures/environment/radiance-values.hdr");
    let payload =
        EnvironmentImporter::load_payload(&path, &Default::default(), &Default::default()).unwrap();
    let asset = RenderEnvironmentAsset::from_payload("test-hdr", "radiance", 1, payload).unwrap();
    assert_eq!(asset.metadata().exposure_product(), 3.0);
    assert_eq!(asset.rgba32f()[7], [1024.0, 1024.0, 1024.0, 1.0]);
    assert_eq!(asset.quantization().max_absolute_error, 0.0);
    assert_eq!(asset.rgba16f_le().len(), 8 * 4 * 8);
    assert_eq!(
        &asset.rgba16f_le()[7 * 8..7 * 8 + 2],
        0x6400_u16.to_le_bytes()
    );
}
