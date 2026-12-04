use super::{
    super::{types::*, ComputeError as E},
    TextureDescriptor,
};
pub(in crate::canvas_wgpu::compute) fn view_dimension(
    v: ComputeTextureViewDimension,
) -> wgpu::TextureViewDimension {
    match v {
        ComputeTextureViewDimension::D2 => wgpu::TextureViewDimension::D2,
        ComputeTextureViewDimension::D2Array => wgpu::TextureViewDimension::D2Array,
        ComputeTextureViewDimension::D3 => wgpu::TextureViewDimension::D3,
        ComputeTextureViewDimension::Cube => wgpu::TextureViewDimension::Cube,
        ComputeTextureViewDimension::CubeArray => wgpu::TextureViewDimension::CubeArray,
    }
}
pub(in crate::canvas_wgpu::compute) fn validate(
    t: &TextureDescriptor,
    v: ComputeTextureView,
) -> Result<(), E> {
    let mip_end = v.base_mip.checked_add(v.mip_count);
    let layer_end = v.base_layer.checked_add(v.layer_count);
    if v.mip_count == 0
        || mip_end.is_none_or(|e| e > t.mip_count)
        || v.layer_count == 0
        || layer_end.is_none_or(|e| e > t.extent[2])
    {
        return Err(E::Invalid("Texture view mip/layer越界".into()));
    }
    let valid = match v.dimension {
        ComputeTextureViewDimension::D3 => {
            t.dimension == ComputeTextureDimension::D3 && v.base_layer == 0 && v.layer_count == 1
        }
        ComputeTextureViewDimension::D2 => {
            t.dimension == ComputeTextureDimension::D2 && v.layer_count == 1
        }
        ComputeTextureViewDimension::D2Array => t.dimension == ComputeTextureDimension::D2,
        ComputeTextureViewDimension::Cube => {
            t.dimension == ComputeTextureDimension::D2
                && t.extent[0] == t.extent[1]
                && v.layer_count == 6
        }
        ComputeTextureViewDimension::CubeArray => {
            t.dimension == ComputeTextureDimension::D2
                && t.extent[0] == t.extent[1]
                && v.layer_count.is_multiple_of(6)
        }
    };
    if !valid {
        return Err(E::Invalid("Texture实际维数与view形状不同".into()));
    }
    Ok(())
}
pub(in crate::canvas_wgpu::compute) fn overlap(
    a: ComputeTextureView,
    b: ComputeTextureView,
) -> bool {
    a.base_mip < b.base_mip + b.mip_count
        && b.base_mip < a.base_mip + a.mip_count
        && a.base_layer < b.base_layer + b.layer_count
        && b.base_layer < a.base_layer + a.layer_count
}
pub(in crate::canvas_wgpu::compute) fn create(
    t: &wgpu::Texture,
    v: ComputeTextureView,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        label: Some("Xor Compute subresource view"),
        usage: Some(usage),
        dimension: Some(view_dimension(v.dimension)),
        base_mip_level: v.base_mip,
        mip_level_count: Some(v.mip_count),
        base_array_layer: v.base_layer,
        array_layer_count: if v.dimension == ComputeTextureViewDimension::D3 {
            None
        } else {
            Some(v.layer_count)
        },
        ..Default::default()
    })
}
