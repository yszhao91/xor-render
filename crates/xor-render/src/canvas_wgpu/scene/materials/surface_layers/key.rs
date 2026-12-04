//! 三张图片的名称、采样器、坐标和声明presence共同形成GPU内容身份。
use crate::production::RenderMaterialTextures;
use xor_asset::{TextureSamplerDescriptor, TextureUvTransform};
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene::materials) struct SurfaceLayerKey {
    pub names: [Option<String>; 3],
    pub samplers: [TextureSamplerDescriptor; 3],
    uv: [[u32; 6]; 3],
    present: [bool; 2],
}
impl SurfaceLayerKey {
    pub(in crate::canvas_wgpu::scene::materials) fn new(t: &RenderMaterialTextures) -> Self {
        let a = t.anisotropy.as_ref();
        let s = t.sheen.as_ref();
        Self {
            names: [
                a.and_then(|v| v.texture.clone()),
                s.and_then(|v| v.color.clone()),
                s.and_then(|v| v.roughness.clone()),
            ],
            samplers: [
                a.map(|v| v.samplers.resolved()[0]).unwrap_or_default(),
                s.map(|v| v.samplers.resolved()[0]).unwrap_or_default(),
                s.map(|v| v.samplers.resolved()[1]).unwrap_or_default(),
            ],
            uv: [
                a.map(|v| v.coordinates.resolved()[0]).unwrap_or_default(),
                s.map(|v| v.coordinates.resolved()[0]).unwrap_or_default(),
                s.map(|v| v.coordinates.resolved()[1]).unwrap_or_default(),
            ]
            .map(TextureUvTransform::bit_key),
            present: [a.is_some(), s.is_some()],
        }
    }
    pub(in crate::canvas_wgpu::scene::materials) fn coordinates(&self) -> [TextureUvTransform; 3] {
        self.uv.map(|v| TextureUvTransform {
            tex_coord: v[0],
            offset: [f32::from_bits(v[1]), f32::from_bits(v[2])],
            rotation: f32::from_bits(v[3]),
            scale: [f32::from_bits(v[4]), f32::from_bits(v[5])],
        })
    }
    pub(in crate::canvas_wgpu::scene::materials) fn anisotropy(
        &self,
    ) -> Option<xor_asset::MaterialAnisotropyTextures> {
        self.present[0].then(|| xor_asset::MaterialAnisotropyTextures {
            texture: self.names[0].clone(),
            samplers: xor_asset::AnisotropyTextureSamplers::from_slots([Some(self.samplers[0])]),
            coordinates: xor_asset::AnisotropyTextureCoordinates::from_slots([Some(
                self.coordinates()[0],
            )]),
        })
    }
    pub(in crate::canvas_wgpu::scene::materials) fn sheen(
        &self,
    ) -> Option<xor_asset::MaterialSheenTextures> {
        self.present[1].then(|| xor_asset::MaterialSheenTextures {
            color: self.names[1].clone(),
            roughness: self.names[2].clone(),
            samplers: xor_asset::SheenTextureSamplers::from_slots([
                Some(self.samplers[1]),
                Some(self.samplers[2]),
            ]),
            coordinates: xor_asset::SheenTextureCoordinates::from_slots([
                Some(self.coordinates()[1]),
                Some(self.coordinates()[2]),
            ]),
        })
    }
}
