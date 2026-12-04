//! 对齐wgpu-core29 device/resource.rs的describe_format_features实际授权合同。
#[cfg(test)]
mod tests;

pub(crate) fn authorized(
    format: wgpu::TextureFormat,
    requested: wgpu::Features,
    downlevel: wgpu::DownlevelFlags,
    mut actual: wgpu::TextureFormatFeatures,
) -> wgpu::TextureFormatFeatures {
    if !requested.contains(format.required_features()) {
        return wgpu::TextureFormatFeatures {
            allowed_usages: wgpu::TextureUsages::empty(),
            flags: wgpu::TextureFormatFeatureFlags::empty(),
        };
    }
    // downlevel不能直接信任WebGPU保证；此分支与实际Device验证一致。
    if requested.contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
        || !downlevel.contains(wgpu::DownlevelFlags::WEBGPU_TEXTURE_FORMAT_SUPPORT)
    {
        if matches!(
            format,
            wgpu::TextureFormat::R32Float
                | wgpu::TextureFormat::Rg32Float
                | wgpu::TextureFormat::Rgba32Float
        ) && !requested.contains(wgpu::Features::FLOAT32_FILTERABLE)
        {
            actual
                .flags
                .remove(wgpu::TextureFormatFeatureFlags::FILTERABLE);
        }
        actual
    } else {
        format.guaranteed_format_features(requested)
    }
}
