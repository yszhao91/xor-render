//! Model8玻璃标量/距离/metric显式bit编码；Infinite不借浮点Infinity或None。
use super::*;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::importers::model_importer::payload) struct Transmission {
    pub factor: u32,
    pub texture: Option<ModelTextureReference>,
}
impl Transmission {
    pub fn from_data(v: &ModelTransmissionData) -> Self {
        Self {
            factor: v.parameters.factor.to_bits(),
            texture: v.factor_texture,
        }
    }
    pub fn into_data(self) -> ModelTransmissionData {
        ModelTransmissionData {
            parameters: crate::TransmissionParameters {
                factor: f32::from_bits(self.factor),
            },
            factor_texture: self.texture,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::importers::model_importer::payload) struct Volume {
    pub factors: [u32; 4],
    pub distance: Distance,
    pub texture: Option<ModelTextureReference>,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::importers::model_importer::payload) struct Distance {
    pub tag: u8,
    pub bits: u32,
}
impl Distance {
    pub fn value(self) -> XorResult<crate::VolumeAttenuationDistance> {
        use crate::VolumeAttenuationDistance as D;
        let d = match (self.tag, self.bits) {
            (0, 0) => D::Infinite,
            (1, bits) => D::Finite(f32::from_bits(bits)),
            _ => return Err(fail("体积距离标签/保留bits无效")),
        };
        d.validate()?;
        Ok(d)
    }
}
impl Volume {
    pub fn from_data(v: &ModelVolumeData) -> Self {
        use crate::VolumeAttenuationDistance as D;
        let p = v.parameters;
        let distance = match p.attenuation_distance {
            D::Infinite => Distance { tag: 0, bits: 0 },
            D::Finite(v) => Distance {
                tag: 1,
                bits: v.to_bits(),
            },
        };
        Self {
            factors: [
                p.thickness,
                p.attenuation_color[0],
                p.attenuation_color[1],
                p.attenuation_color[2],
            ]
            .map(f32::to_bits),
            distance,
            texture: v.thickness_texture,
        }
    }
    pub fn into_data(self) -> ModelVolumeData {
        let [thickness, r, g, b] = self.factors.map(f32::from_bits);
        // 仅借用预检通过后消费；typed material预检先显式检查distance标签。
        ModelVolumeData {
            parameters: crate::VolumeParameters {
                thickness,
                attenuation_distance: self.distance.value().expect("距离已借用验证"),
                attenuation_color: [r, g, b],
            },
            thickness_texture: self.texture,
        }
    }
}
pub(in crate::importers::model_importer::payload) fn metric(
    bits: [u64; 9],
) -> XorResult<crate::ModelVolumeTransform> {
    let m = crate::ModelVolumeTransform {
        baked_from_mesh: std::array::from_fn(|c| {
            std::array::from_fn(|r| f64::from_bits(bits[c * 3 + r]))
        }),
    };
    m.validate()?;
    Ok(m)
}
