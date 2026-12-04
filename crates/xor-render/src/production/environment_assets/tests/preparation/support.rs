//! 参考和候选共享输入；原始float位码、完整输出字节与统计均逐项核对。
use super::*;
use crate::production::environment_assets::test_support::{pack_for_test, CpuPreparationVariant};
pub(super) const VARIANTS: [CpuPreparationVariant; 3] = [
    CpuPreparationVariant::Reference,
    CpuPreparationVariant::TrustedScalar,
    CpuPreparationVariant::TrustedBulk,
];
pub(super) fn payload(width: u32, height: u32, pixels: Vec<[f32; 4]>) -> EnvironmentPayload {
    EnvironmentPayload::from_rgba32f(width, height, pixels.into(), Default::default()).unwrap()
}
pub(super) fn components(values: &[f32]) -> EnvironmentPayload {
    let pixels = values.len().div_ceil(3);
    let mut height = 1_u32;
    while ((2 * height * height) as usize) < pixels {
        height += 1;
    }
    let mut rgba = vec![[0.0, 0.0, 0.0, 1.0]; (2 * height * height) as usize];
    for (index, value) in values.iter().copied().enumerate() {
        rgba[index / 3][index % 3] = value;
    }
    payload(2 * height, height, rgba)
}
pub(super) fn stats_equal(a: &EnvironmentQuantization, b: &EnvironmentQuantization) {
    assert_eq!(a.rgb_sample_count, b.rgb_sample_count);
    assert_eq!(a.nonzero_rgb_samples, b.nonzero_rgb_samples);
    assert_eq!(a.underflow_rgb_samples, b.underflow_rgb_samples);
    assert_eq!(
        a.max_absolute_error.to_bits(),
        b.max_absolute_error.to_bits()
    );
    assert_eq!(
        a.max_relative_error.to_bits(),
        b.max_relative_error.to_bits()
    );
    assert_eq!(
        a.rms_absolute_error.to_bits(),
        b.rms_absolute_error.to_bits()
    );
}
pub(super) fn bytes_equal(a: &[u8], b: &[u8]) {
    assert_eq!(a.len(), b.len());
    for (index, (a, b)) in a.iter().zip(b).enumerate() {
        assert_eq!(a, b, "half小端字节索引={index}");
    }
}
pub(super) fn assets_equal(a: &RenderEnvironmentAsset, b: &RenderEnvironmentAsset) {
    use sha2::Digest;
    assert_eq!(a.asset_key(), b.asset_key());
    assert_eq!(a.revision(), b.revision());
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    assert_eq!(a.content_id(), b.content_id());
    assert_eq!(a.metadata(), b.metadata());
    assert_eq!(a.rgba32f().len(), b.rgba32f().len());
    for (pixel, (a, b)) in a.rgba32f().iter().zip(b.rgba32f()).enumerate() {
        for axis in 0..4 {
            assert_eq!(
                a[axis].to_bits(),
                b[axis].to_bits(),
                "源像素={pixel}分量={axis}"
            );
        }
    }
    bytes_equal(a.rgba16f_le(), b.rgba16f_le());
    assert_eq!(
        sha2::Sha256::digest(a.rgba16f_le()),
        sha2::Sha256::digest(b.rgba16f_le())
    );
    stats_equal(a.quantization(), b.quantization());
}
pub(super) fn all_variants(input: &EnvironmentPayload) -> Vec<RenderEnvironmentAsset> {
    let mut assets = Vec::new();
    for variant in VARIANTS {
        let (asset, _) = RenderEnvironmentAsset::prepare_for_test(
            "e38-可信来源",
            "完整环境",
            17,
            input.clone(),
            variant,
        )
        .unwrap();
        assert_eq!(asset.namespace(), "e38-可信来源");
        assert_eq!(asset.key(), "完整环境");
        assert_eq!(asset.revision(), 17);
        assert_eq!(asset.rgba32f().as_ptr(), input.rgba32f().as_ptr());
        if let Some(first) = assets.first() {
            assets_equal(first, &asset);
        }
        assets.push(asset);
    }
    let actual =
        RenderEnvironmentAsset::from_payload("e38-可信来源", "完整环境", 17, input.clone())
            .unwrap();
    assets_equal(&assets[0], &actual);
    for variant in VARIANTS {
        let (bytes, stats) = pack_for_test(input.rgba32f(), variant).unwrap();
        bytes_equal(&bytes, actual.rgba16f_le());
        stats_equal(&stats, actual.quantization());
    }
    assets
}
pub(super) fn rgb_codes(bytes: &[u8], expected: &[u16]) {
    for (index, code) in expected.iter().copied().enumerate() {
        let offset = (index / 3 * 4 + index % 3) * 2;
        let actual = u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap());
        assert_eq!(actual, code, "独立RNE码：RGB索引={index}");
    }
    let (pixels, remainder) = bytes.as_chunks::<8>();
    assert!(remainder.is_empty(), "RGBA16F必须完整8B像素");
    for pixel in pixels {
        assert_eq!(&pixel[6..8], &0x3c00_u16.to_le_bytes(), "alpha必须仍为1");
    }
}
