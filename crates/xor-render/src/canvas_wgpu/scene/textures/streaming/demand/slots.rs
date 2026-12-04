//! 与作者十五槽ordinal同序；不改变sampler、UV、role或Cook配方。
use crate::production::RenderMaterialTextures;
use xor_asset::{TextureSamplerDescriptor as Sampler, TextureUvTransform as Uv};
pub(super) fn all(t: &RenderMaterialTextures) -> [(Option<&str>, Uv, Sampler); 15] {
    let coat_uv = t
        .clearcoat
        .as_ref()
        .map(|v| v.coordinates.resolved())
        .unwrap_or_default();
    let spec_uv = t
        .specular
        .as_ref()
        .map(|v| v.coordinates.resolved())
        .unwrap_or_default();
    let trans_uv = t
        .transmission
        .as_ref()
        .map(|v| v.coordinates.resolved())
        .unwrap_or_default();
    let volume_uv = t
        .volume
        .as_ref()
        .map(|v| v.coordinates.resolved())
        .unwrap_or_default();
    let aniso_uv = t
        .anisotropy
        .as_ref()
        .map(|v| v.coordinates.resolved())
        .unwrap_or_default();
    let sheen_uv = t
        .sheen
        .as_ref()
        .map(|v| v.coordinates.resolved())
        .unwrap_or_default();
    let coords = t
        .coordinates
        .resolved()
        .into_iter()
        .chain(coat_uv)
        .chain(spec_uv)
        .chain(trans_uv)
        .chain(volume_uv)
        .chain(aniso_uv)
        .chain(sheen_uv)
        .collect::<Vec<_>>();
    let coat = t
        .clearcoat
        .as_ref()
        .map(|v| v.samplers.resolved())
        .unwrap_or_default();
    let spec = t
        .specular
        .as_ref()
        .map(|v| v.samplers.resolved())
        .unwrap_or_default();
    let trans = t
        .transmission
        .as_ref()
        .map(|v| v.samplers.resolved())
        .unwrap_or_default();
    let volume = t
        .volume
        .as_ref()
        .map(|v| v.samplers.resolved())
        .unwrap_or_default();
    let aniso = t
        .anisotropy
        .as_ref()
        .map(|v| v.samplers.resolved())
        .unwrap_or_default();
    let sheen = t
        .sheen
        .as_ref()
        .map(|v| v.samplers.resolved())
        .unwrap_or_default();
    let samplers = t
        .samplers
        .resolved()
        .into_iter()
        .chain(coat)
        .chain(spec)
        .chain(trans)
        .chain(volume)
        .chain(aniso)
        .chain(sheen)
        .collect::<Vec<_>>();
    let names = t.texture_name_slots();
    std::array::from_fn(|i| (names[i], coords[i], samplers[i]))
}
