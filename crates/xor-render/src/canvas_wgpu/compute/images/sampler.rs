use super::super::{types::*, ComputeError as E};
pub(super) fn validate(s: &ComputeSamplerInput) -> Result<(), E> {
    let linear = |f| f == ComputeFilterMode::Linear;
    if !s.lod_min.is_finite()
        || !s.lod_max.is_finite()
        || s.lod_min < 0.
        || s.lod_max < s.lod_min
        || s.anisotropy == 0
        || s.anisotropy > 16
        || (s.anisotropy > 1
            && ![s.mag_filter, s.min_filter, s.mipmap_filter]
                .into_iter()
                .all(linear))
    {
        return Err(E::Invalid("Sampler LOD/anisotropy/filter组合非法".into()));
    }
    Ok(())
}
pub(super) fn filtering(s: &ComputeSamplerInput) -> bool {
    s.anisotropy > 1
        || [s.mag_filter, s.min_filter, s.mipmap_filter].contains(&ComputeFilterMode::Linear)
}
fn address(a: ComputeAddressMode) -> wgpu::AddressMode {
    match a {
        ComputeAddressMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
        ComputeAddressMode::Repeat => wgpu::AddressMode::Repeat,
        ComputeAddressMode::MirrorRepeat => wgpu::AddressMode::MirrorRepeat,
    }
}
fn filter(a: ComputeFilterMode) -> wgpu::FilterMode {
    match a {
        ComputeFilterMode::Nearest => wgpu::FilterMode::Nearest,
        ComputeFilterMode::Linear => wgpu::FilterMode::Linear,
    }
}
pub(in crate::canvas_wgpu::compute) fn create(
    device: &wgpu::Device,
    s: &ComputeSamplerInput,
) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Xor Compute sampler"),
        address_mode_u: address(s.address_u),
        address_mode_v: address(s.address_v),
        address_mode_w: address(s.address_w),
        mag_filter: filter(s.mag_filter),
        min_filter: filter(s.min_filter),
        mipmap_filter: match s.mipmap_filter {
            ComputeFilterMode::Nearest => wgpu::MipmapFilterMode::Nearest,
            ComputeFilterMode::Linear => wgpu::MipmapFilterMode::Linear,
        },
        lod_min_clamp: s.lod_min,
        lod_max_clamp: s.lod_max,
        anisotropy_clamp: s.anisotropy,
        ..Default::default()
    })
}
