//! 独立三槽资源身份；scalar仍在112B参数表，不按factor/roughness拆Storage批。
mod bindings;
mod deferred;
mod source_validation;
pub(super) use source_validation::validate as validate_coating_sources;
mod plan;
mod sampling;
#[cfg(test)]
#[path = "coating/tests.rs"]
mod tests;
use crate::production::TextureUvTransform;
pub(super) use bindings::{coated_binding_entries, create_coated_binding};
pub(super) use plan::CoatBindingPlan;
pub(super) use sampling::{CoatSamplingKey, CoatSamplingOwner};
use xor_asset::{MaterialClearcoatTextures, TextureSamplerDescriptor};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct CoatBindingKey {
    textures: [Option<String>; 3],
    samplers: [TextureSamplerDescriptor; 3],
    coordinates: [[u32; 6]; 3],
}
impl CoatBindingKey {
    pub(super) fn new(source: Option<&MaterialClearcoatTextures>) -> Self {
        Self {
            textures: source.map_or([None, None, None], |c| {
                [c.factor.clone(), c.roughness.clone(), c.normal.clone()]
            }),
            samplers: source.map(|c| c.samplers.resolved()).unwrap_or_default(),
            coordinates: source
                .map(|c| c.coordinates.resolved())
                .unwrap_or([TextureUvTransform::default(); 3])
                .map(TextureUvTransform::bit_key),
        }
    }
    pub(super) fn textures(&self) -> MaterialClearcoatTextures {
        MaterialClearcoatTextures {
            factor: self.textures[0].clone(),
            roughness: self.textures[1].clone(),
            normal: self.textures[2].clone(),
            samplers: xor_asset::ClearcoatTextureSamplers::from_slots(self.samplers.map(Some)),
            coordinates: xor_asset::ClearcoatTextureCoordinates::from_slots(self.coordinates.map(
                |v| {
                    Some(TextureUvTransform {
                        tex_coord: v[0],
                        offset: [f32::from_bits(v[1]), f32::from_bits(v[2])],
                        rotation: f32::from_bits(v[3]),
                        scale: [f32::from_bits(v[4]), f32::from_bits(v[5])],
                    })
                },
            )),
        }
    }
}
