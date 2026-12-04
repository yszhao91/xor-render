//! 层参数只存floatbits，借用预检验证后才创建大型几何/图片owner。
use super::*;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::importers::model_importer::payload) struct Clearcoat {
    pub factors: [u32; 3],
    pub textures: [Option<ModelTextureReference>; 3],
}
impl Clearcoat {
    pub fn from_data(value: &super::super::super::ModelClearcoatData) -> Self {
        let p = value.parameters;
        Self {
            factors: [p.factor, p.roughness, p.normal_scale].map(f32::to_bits),
            textures: [
                value.factor_texture,
                value.roughness_texture,
                value.normal_texture,
            ],
        }
    }
    pub fn into_data(self) -> super::super::super::ModelClearcoatData {
        let [factor, roughness, normal_scale] = self.factors.map(f32::from_bits);
        super::super::super::ModelClearcoatData {
            parameters: crate::ClearcoatParameters {
                factor,
                roughness,
                normal_scale,
            },
            factor_texture: self.textures[0],
            roughness_texture: self.textures[1],
            normal_texture: self.textures[2],
        }
    }
    pub fn validate(&self) -> XorResult<()> {
        let [factor, roughness, normal_scale] = self.factors.map(f32::from_bits);
        super::super::super::ModelClearcoatData {
            parameters: crate::ClearcoatParameters {
                factor,
                roughness,
                normal_scale,
            },
            factor_texture: self.textures[0],
            roughness_texture: self.textures[1],
            normal_texture: self.textures[2],
        }
        .validate()
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::importers::model_importer::payload) struct Specular {
    pub factors: [u32; 4],
    pub textures: [Option<ModelTextureReference>; 2],
}
impl Specular {
    pub fn from_data(value: &super::super::super::ModelSpecularData) -> Self {
        let p = value.parameters;
        Self {
            factors: [p.factor, p.color[0], p.color[1], p.color[2]].map(f32::to_bits),
            textures: [value.factor_texture, value.color_texture],
        }
    }
    pub fn into_data(self) -> super::super::super::ModelSpecularData {
        let [factor, r, g, b] = self.factors.map(f32::from_bits);
        super::super::super::ModelSpecularData {
            parameters: crate::SpecularParameters {
                factor,
                color: [r, g, b],
            },
            factor_texture: self.textures[0],
            color_texture: self.textures[1],
        }
    }
}
