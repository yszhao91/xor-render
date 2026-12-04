//! 设备未授权的Adapter额外能力、降级设备和必要格式特性不能漏入生产准入。
use super::authorized;
use wgpu::{
    DownlevelFlags, Features, TextureFormat, TextureFormatFeatureFlags, TextureFormatFeatures,
    TextureUsages,
};

fn actual(flags: TextureFormatFeatureFlags) -> TextureFormatFeatures {
    TextureFormatFeatures {
        allowed_usages: TextureUsages::RENDER_ATTACHMENT,
        flags,
    }
}

#[test]
fn adapter_extra_samples_require_requested_native_format_feature() {
    let actual = actual(
        TextureFormatFeatureFlags::MULTISAMPLE_X4 | TextureFormatFeatureFlags::MULTISAMPLE_X8,
    );
    let baseline = authorized(
        TextureFormat::Rgba8Unorm,
        Features::empty(),
        DownlevelFlags::WEBGPU_TEXTURE_FORMAT_SUPPORT,
        actual,
    );
    assert!(baseline.flags.sample_count_supported(4));
    assert!(!baseline.flags.sample_count_supported(8));
    let native = authorized(
        TextureFormat::Rgba8Unorm,
        Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES,
        DownlevelFlags::WEBGPU_TEXTURE_FORMAT_SUPPORT,
        actual,
    );
    assert!(native.flags.sample_count_supported(8));
}

#[test]
fn downlevel_reads_actual_format_support_instead_of_assuming_webgpu() {
    let actual = TextureFormatFeatures {
        allowed_usages: TextureUsages::TEXTURE_BINDING,
        flags: TextureFormatFeatureFlags::empty(),
    };
    let limited = authorized(
        TextureFormat::Rgba8Unorm,
        Features::empty(),
        DownlevelFlags::empty(),
        actual,
    );
    assert!(!limited.flags.sample_count_supported(4));
    assert!(
        !limited
            .allowed_usages
            .contains(TextureUsages::RENDER_ATTACHMENT)
    );
}

#[test]
fn optional_format_itself_requires_requested_compression() {
    let limited = authorized(
        TextureFormat::Bc1RgbaUnorm,
        Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES,
        DownlevelFlags::empty(),
        actual(TextureFormatFeatureFlags::all()),
    );
    assert!(limited.allowed_usages.is_empty());
    assert!(limited.flags.is_empty());
}

#[test]
fn float32_filtering_requires_its_requested_feature_even_in_native_domain() {
    let requested = Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
    let actual = actual(TextureFormatFeatureFlags::FILTERABLE);
    assert!(
        !authorized(
            TextureFormat::Rgba32Float,
            requested,
            DownlevelFlags::empty(),
            actual
        )
        .flags
        .contains(TextureFormatFeatureFlags::FILTERABLE)
    );
    assert!(
        authorized(
            TextureFormat::Rgba32Float,
            requested | Features::FLOAT32_FILTERABLE,
            DownlevelFlags::empty(),
            actual
        )
        .flags
        .contains(TextureFormatFeatureFlags::FILTERABLE)
    );
}
