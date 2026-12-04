//! 每纹理槽的后端无关采样身份；固定108种合法组合，不与图片/语义mip身份混合。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

/// UV每轴寻址；与glTF合法wrap值一一对应。
#[repr(u8)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureAddressMode {
    #[default]
    Repeat,
    ClampToEdge,
    MirrorRepeat,
}
#[repr(u8)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// 放大时的近邻或线性过滤。
pub enum TextureMagFilter {
    Nearest,
    #[default]
    Linear,
}
#[repr(u8)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// 缩小时的六种glTF过滤，前两种只读取作者level0。
pub enum TextureMinFilter {
    Nearest,
    Linear,
    NearestMipmapNearest,
    LinearMipmapNearest,
    NearestMipmapLinear,
    #[default]
    LinearMipmapLinear,
}

/// 缺省沿旧Repeat/Linear/trilinear；合法无mip过滤必须采作者level0。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextureSamplerDescriptor {
    pub wrap_s: TextureAddressMode,
    pub wrap_t: TextureAddressMode,
    pub mag_filter: TextureMagFilter,
    pub min_filter: TextureMinFilter,
}
impl TextureSamplerDescriptor {
    /// 描述的完整有限域，缓存不随资产数量增长。
    pub const COMBINATION_COUNT: usize = 108;
    /// 是否使用mip层过滤；false与裁尾first>0不兼容。
    pub fn uses_mipmaps(self) -> bool {
        !matches!(
            self.min_filter,
            TextureMinFilter::Nearest | TextureMinFilter::Linear
        )
    }
    /// 是否沿用旧Repeat/Linear/trilinear采样身份。
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// 固定wire次序S/T/mag/min；未知值严格拒绝，不能sanitized改作者意图。
    pub fn codes(self) -> [u8; 4] {
        [
            self.wrap_s as u8,
            self.wrap_t as u8,
            self.mag_filter as u8,
            self.min_filter as u8,
        ]
    }
    pub fn from_codes([s, t, mag, min]: [u8; 4]) -> XorResult<Self> {
        let address = |v| match v {
            0 => Ok(TextureAddressMode::Repeat),
            1 => Ok(TextureAddressMode::ClampToEdge),
            2 => Ok(TextureAddressMode::MirrorRepeat),
            _ => Err(XorError::message("未知纹理wrap模式")),
        };
        Ok(Self {
            wrap_s: address(s)?,
            wrap_t: address(t)?,
            mag_filter: match mag {
                0 => TextureMagFilter::Nearest,
                1 => TextureMagFilter::Linear,
                _ => return Err(XorError::message("未知纹理mag过滤")),
            },
            min_filter: match min {
                0 => TextureMinFilter::Nearest,
                1 => TextureMinFilter::Linear,
                2 => TextureMinFilter::NearestMipmapNearest,
                3 => TextureMinFilter::LinearMipmapNearest,
                4 => TextureMinFilter::NearestMipmapLinear,
                5 => TextureMinFilter::LinearMipmapLinear,
                _ => return Err(XorError::message("未知纹理min过滤")),
            },
        })
    }
    /// 相同描述恒映射到固定有限缓存槽，不按资产名/修订扩张。
    pub fn cache_index(self) -> usize {
        let [s, t, mag, min] = self.codes();
        (((usize::from(s) * 3 + usize::from(t)) * 2 + usize::from(mag)) * 6) + usize::from(min)
    }
}

/// None在实例中继承；Some(default)显式重置。次序与实际五槽GPU绑定相同。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialTextureSamplers {
    pub base_color: Option<TextureSamplerDescriptor>,
    pub normal: Option<TextureSamplerDescriptor>,
    pub metallic_roughness: Option<TextureSamplerDescriptor>,
    pub occlusion: Option<TextureSamplerDescriptor>,
    pub emissive: Option<TextureSamplerDescriptor>,
}
impl MaterialTextureSamplers {
    /// 按base/normal/MR/AO/emissive返回可继承描述。
    pub fn slots(self) -> [Option<TextureSamplerDescriptor>; 5] {
        [
            self.base_color,
            self.normal,
            self.metallic_roughness,
            self.occlusion,
            self.emissive,
        ]
    }
    /// 从固定五槽次序重建作者描述，不改变None。
    pub fn from_slots(
        [base_color, normal, metallic_roughness, occlusion, emissive]: [Option<TextureSamplerDescriptor>;
            5],
    ) -> Self {
        Self {
            base_color,
            normal,
            metallic_roughness,
            occlusion,
            emissive,
        }
    }
    /// 基础材质未指定槽使用缺省描述。
    pub fn resolved(self) -> [TextureSamplerDescriptor; 5] {
        self.slots().map(Option::unwrap_or_default)
    }
    /// 所有槽均未显式指定，旧序列化可完全省略。
    pub fn is_empty(&self) -> bool {
        self.slots().iter().all(Option::is_none)
    }
    /// 实例None继承、Some（包括缺省描述）覆盖对应父槽。
    pub fn apply_overrides(&mut self, source: Self) {
        *self = Self::from_slots(core::array::from_fn(|i| {
            source.slots()[i].or(self.slots()[i])
        }));
    }
}

#[cfg(test)]
mod tests;
