//! 图片路径和Sampler沿原Eq；所有层UV沿原bit_key，保作者Option而不调用resolved。
use crate::production::RenderMaterialTextures;
use xor_asset::{
    MaterialAnisotropyTextures, MaterialClearcoatTextures, MaterialSheenTextures,
    MaterialSpecularTextures, MaterialTransmissionTextures, MaterialVolumeTextures,
    TextureUvTransform,
};

pub(super) fn same(a: &RenderMaterialTextures, b: &RenderMaterialTextures) -> bool {
    let RenderMaterialTextures {
        base_color,
        normal,
        metallic_roughness,
        occlusion,
        emissive,
        samplers,
        coordinates,
        clearcoat,
        specular,
        transmission,
        volume,
        anisotropy,
        sheen,
    } = a;
    base_color == &b.base_color
        && normal == &b.normal
        && metallic_roughness == &b.metallic_roughness
        && occlusion == &b.occlusion
        && emissive == &b.emissive
        && samplers == &b.samplers
        && uv_same(coordinates.slots(), b.coordinates.slots())
        && optional_same(clearcoat, &b.clearcoat, coat_same)
        && optional_same(specular, &b.specular, specular_same)
        && optional_same(transmission, &b.transmission, transmission_same)
        && optional_same(volume, &b.volume, volume_same)
        && optional_same(anisotropy, &b.anisotropy, anisotropy_same)
        && optional_same(sheen, &b.sheen, sheen_same)
}

fn optional_same<T>(a: &Option<T>, b: &Option<T>, equal: impl Fn(&T, &T) -> bool) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => equal(a, b),
        _ => false,
    }
}
fn uv_same<const N: usize>(
    a: [Option<TextureUvTransform>; N],
    b: [Option<TextureUvTransform>; N],
) -> bool {
    a.map(|uv| uv.map(TextureUvTransform::bit_key))
        == b.map(|uv| uv.map(TextureUvTransform::bit_key))
}
fn coat_same(a: &MaterialClearcoatTextures, b: &MaterialClearcoatTextures) -> bool {
    let MaterialClearcoatTextures {
        factor,
        roughness,
        normal,
        samplers,
        coordinates,
    } = a;
    factor == &b.factor
        && roughness == &b.roughness
        && normal == &b.normal
        && samplers == &b.samplers
        && uv_same(coordinates.slots(), b.coordinates.slots())
}
fn specular_same(a: &MaterialSpecularTextures, b: &MaterialSpecularTextures) -> bool {
    let MaterialSpecularTextures {
        factor,
        color,
        samplers,
        coordinates,
    } = a;
    factor == &b.factor
        && color == &b.color
        && samplers == &b.samplers
        && uv_same(coordinates.slots(), b.coordinates.slots())
}
fn transmission_same(a: &MaterialTransmissionTextures, b: &MaterialTransmissionTextures) -> bool {
    let MaterialTransmissionTextures {
        factor,
        samplers,
        coordinates,
    } = a;
    factor == &b.factor
        && samplers == &b.samplers
        && uv_same(coordinates.slots(), b.coordinates.slots())
}
fn volume_same(a: &MaterialVolumeTextures, b: &MaterialVolumeTextures) -> bool {
    let MaterialVolumeTextures {
        thickness,
        samplers,
        coordinates,
    } = a;
    thickness == &b.thickness
        && samplers == &b.samplers
        && uv_same(coordinates.slots(), b.coordinates.slots())
}
fn anisotropy_same(a: &MaterialAnisotropyTextures, b: &MaterialAnisotropyTextures) -> bool {
    let MaterialAnisotropyTextures {
        texture,
        samplers,
        coordinates,
    } = a;
    texture == &b.texture
        && samplers == &b.samplers
        && uv_same(coordinates.slots(), b.coordinates.slots())
}
fn sheen_same(a: &MaterialSheenTextures, b: &MaterialSheenTextures) -> bool {
    let MaterialSheenTextures {
        color,
        roughness,
        samplers,
        coordinates,
    } = a;
    color == &b.color
        && roughness == &b.roughness
        && samplers == &b.samplers
        && uv_same(coordinates.slots(), b.coordinates.slots())
}
