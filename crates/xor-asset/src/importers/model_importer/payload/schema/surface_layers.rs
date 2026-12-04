//! 新层全部floatbits；Some(default)仍选v10，无层不改变原1..9任何字节。
use super::*;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::importers::model_importer::payload) struct Anisotropy {
    pub factors: [u32; 2],
    pub texture: Option<ModelTextureReference>,
}
impl Anisotropy {
    pub fn from_data(v: &ModelAnisotropyData) -> Self {
        Self {
            factors: [v.parameters.strength, v.parameters.rotation].map(f32::to_bits),
            texture: v.texture,
        }
    }
    pub fn into_data(self) -> ModelAnisotropyData {
        let [strength, rotation] = self.factors.map(f32::from_bits);
        ModelAnisotropyData {
            parameters: crate::AnisotropyParameters { strength, rotation },
            texture: self.texture,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::importers::model_importer::payload) struct Sheen {
    pub factors: [u32; 4],
    pub textures: [Option<ModelTextureReference>; 2],
}
impl Sheen {
    pub fn from_data(v: &ModelSheenData) -> Self {
        let p = v.parameters;
        Self {
            factors: [p.color[0], p.color[1], p.color[2], p.roughness].map(f32::to_bits),
            textures: [v.color_texture, v.roughness_texture],
        }
    }
    pub fn into_data(self) -> ModelSheenData {
        let [r, g, b, roughness] = self.factors.map(f32::from_bits);
        ModelSheenData {
            parameters: crate::SheenParameters {
                color: [r, g, b],
                roughness,
            },
            color_texture: self.textures[0],
            roughness_texture: self.textures[1],
        }
    }
}
