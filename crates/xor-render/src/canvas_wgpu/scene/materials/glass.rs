//! 透射R和厚度G拥有独立96B采样身份；Alpha仍来自原五槽。
mod bindings;
mod deferred;
mod plan;
mod sampling;
mod source_validation;
pub(super) use bindings::{GlassBindingInputs, create_glass_binding, glass_binding_entries};
pub(super) use plan::GlassBindingPlan;
pub(super) use sampling::{GlassSamplingKey, GlassSamplingOwner};
pub(super) use source_validation::validate as validate_glass_sources;
use xor_asset::{TextureSamplerDescriptor, TextureUvTransform};
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct GlassBindingKey {
    pub(super) names: [Option<String>; 2],
    pub(super) samplers: [TextureSamplerDescriptor; 2],
    pub(super) uv: [[u32; 6]; 2],
    present: [bool; 2],
}
impl GlassBindingKey {
    pub(super) fn new(t: &crate::production::RenderMaterialTextures) -> Self {
        Self {
            names: [
                t.transmission.as_ref().and_then(|v| v.factor.clone()),
                t.volume.as_ref().and_then(|v| v.thickness.clone()),
            ],
            samplers: [
                t.transmission
                    .as_ref()
                    .map(|v| v.samplers.resolved()[0])
                    .unwrap_or_default(),
                t.volume
                    .as_ref()
                    .map(|v| v.samplers.resolved()[0])
                    .unwrap_or_default(),
            ],
            uv: [
                t.transmission
                    .as_ref()
                    .map(|v| v.coordinates.resolved()[0])
                    .unwrap_or_default(),
                t.volume
                    .as_ref()
                    .map(|v| v.coordinates.resolved()[0])
                    .unwrap_or_default(),
            ]
            .map(TextureUvTransform::bit_key),
            present: [t.transmission.is_some(), t.volume.is_some()],
        }
    }
    pub(super) fn coordinates(&self) -> [TextureUvTransform; 2] {
        self.uv.map(|v| TextureUvTransform {
            tex_coord: v[0],
            offset: [f32::from_bits(v[1]), f32::from_bits(v[2])],
            rotation: f32::from_bits(v[3]),
            scale: [f32::from_bits(v[4]), f32::from_bits(v[5])],
        })
    }
    pub(super) fn transmission(&self) -> Option<xor_asset::MaterialTransmissionTextures> {
        self.present[0].then(|| xor_asset::MaterialTransmissionTextures {
            factor: self.names[0].clone(),
            samplers: xor_asset::TransmissionTextureSamplers::from_slots([Some(self.samplers[0])]),
            coordinates: xor_asset::TransmissionTextureCoordinates::from_slots([Some(
                self.coordinates()[0],
            )]),
        })
    }
    pub(super) fn volume(&self) -> Option<xor_asset::MaterialVolumeTextures> {
        self.present[1].then(|| xor_asset::MaterialVolumeTextures {
            thickness: self.names[1].clone(),
            samplers: xor_asset::VolumeTextureSamplers::from_slots([Some(self.samplers[1])]),
            coordinates: xor_asset::VolumeTextureCoordinates::from_slots([Some(
                self.coordinates()[1],
            )]),
        })
    }
}
