//! 两贴图只按实际资源族创建；scalar仍在112B表，不按颜色/IOR拆Storage批。
mod bindings;
mod deferred;
mod plan;
mod sampling;
mod source_validation;
#[cfg(test)]
mod tests;
pub(super) use bindings::{create_specular_binding, specular_binding_entries};
pub(super) use plan::SpecBindingPlan;
pub(super) use sampling::{SpecSamplingKey, SpecSamplingOwner};
pub(super) use source_validation::validate as validate_specular_sources;
use xor_asset::{MaterialSpecularTextures, TextureSamplerDescriptor, TextureUvTransform};
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct SpecBindingKey {
    textures: [Option<String>; 2],
    samplers: [TextureSamplerDescriptor; 2],
    coordinates: [[u32; 6]; 2],
}
impl SpecBindingKey {
    pub(super) fn new(source: Option<&MaterialSpecularTextures>) -> Self {
        Self {
            textures: source.map_or([None, None], |s| [s.factor.clone(), s.color.clone()]),
            samplers: source.map(|s| s.samplers.resolved()).unwrap_or_default(),
            coordinates: source
                .map(|s| s.coordinates.resolved())
                .unwrap_or([TextureUvTransform::default(); 2])
                .map(TextureUvTransform::bit_key),
        }
    }
    pub(super) fn textured(&self) -> bool {
        self.textures.iter().any(Option::is_some)
    }
    pub(super) fn textures(&self) -> MaterialSpecularTextures {
        MaterialSpecularTextures {
            factor: self.textures[0].clone(),
            color: self.textures[1].clone(),
            samplers: xor_asset::SpecularTextureSamplers::from_slots(self.samplers.map(Some)),
            coordinates: xor_asset::SpecularTextureCoordinates::from_slots(self.coordinates.map(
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
