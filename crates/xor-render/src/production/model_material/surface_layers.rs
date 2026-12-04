//! glTF新层仍解析同次局部图片，UV/sampler只是该引用的采样属性。
use xor_asset::importers::model_importer::{MaterialData, ModelTextureReference};
use xor_base::XorResult;

type Textures = (
    Option<xor_asset::MaterialAnisotropyTextures>,
    Option<xor_asset::MaterialSheenTextures>,
);

pub(super) fn map(
    source: &MaterialData,
    mut resolve: impl FnMut(&Option<ModelTextureReference>) -> XorResult<Option<String>>,
) -> XorResult<Textures> {
    let anisotropy = source
        .anisotropy
        .as_ref()
        .map(|a| -> XorResult<_> {
            a.validate()?;
            Ok(xor_asset::MaterialAnisotropyTextures {
                texture: resolve(&a.texture)?,
                coordinates: xor_asset::AnisotropyTextureCoordinates::from_slots([coordinate(
                    &a.texture,
                )]),
                samplers: xor_asset::AnisotropyTextureSamplers::from_slots([sampler(&a.texture)]),
            })
        })
        .transpose()?;
    let sheen = source
        .sheen
        .as_ref()
        .map(|s| -> XorResult<_> {
            s.validate()?;
            Ok(xor_asset::MaterialSheenTextures {
                color: resolve(&s.color_texture)?,
                roughness: resolve(&s.roughness_texture)?,
                coordinates: xor_asset::SheenTextureCoordinates::from_slots([
                    coordinate(&s.color_texture),
                    coordinate(&s.roughness_texture),
                ]),
                samplers: xor_asset::SheenTextureSamplers::from_slots([
                    sampler(&s.color_texture),
                    sampler(&s.roughness_texture),
                ]),
            })
        })
        .transpose()?;
    Ok((anisotropy, sheen))
}

fn coordinate(reference: &Option<ModelTextureReference>) -> Option<xor_asset::TextureUvTransform> {
    reference
        .as_ref()
        .map(|r| r.uv_transform)
        .filter(|v| !v.is_default())
}
fn sampler(
    reference: &Option<ModelTextureReference>,
) -> Option<xor_asset::TextureSamplerDescriptor> {
    reference
        .as_ref()
        .map(|r| r.sampler)
        .filter(|v| !v.is_default())
}
