//! 逐槽UV集和KHR变换的唯一作者描述；图像身份不包含坐标状态。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

/// KHR坐标公式为offset + rotation * (scale * uv)，仅支持UV0/UV1。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextureUvTransform {
    pub tex_coord: u32,
    pub offset: [f32; 2],
    pub rotation: f32,
    pub scale: [f32; 2],
}
impl Default for TextureUvTransform {
    fn default() -> Self {
        Self {
            tex_coord: 0,
            offset: [0.0; 2],
            rotation: 0.0,
            scale: [1.0; 2],
        }
    }
}
impl TextureUvTransform {
    /// 作者数据严格准入，不截断UV编号或改写非有限值；零/负scale合法。
    pub fn validate(&self) -> XorResult<()> {
        if self.tex_coord > 1
            || !self
                .offset
                .iter()
                .chain(&self.scale)
                .chain([&self.rotation])
                .all(|v| v.is_finite())
        {
            return Err(XorError::message("纹理坐标只支持UV0/UV1和有限变换"));
        }
        Ok(())
    }
    /// 完整位身份，用于不可变绑定/版本键，保留作者负零。
    pub fn bit_key(self) -> [u32; 6] {
        [
            self.tex_coord,
            self.offset[0].to_bits(),
            self.offset[1].to_bits(),
            self.rotation.to_bits(),
            self.scale[0].to_bits(),
            self.scale[1].to_bits(),
        ]
    }
    /// 只有严格缺省位描述可省略旧wire字段。
    pub fn is_default(&self) -> bool {
        self.bit_key() == Self::default().bit_key()
    }
    /// 纯作者坐标参考；生产GPU使用同顺序，导数不含平移。
    pub fn apply(self, uv: [f32; 2]) -> [f32; 2] {
        let (s, c) = self.rotation.sin_cos();
        let [u, v] = [uv[0] * self.scale[0], uv[1] * self.scale[1]];
        [
            self.offset[0] + c * u - s * v,
            self.offset[1] + s * u + c * v,
        ]
    }
}

/// None在实例中继承，Some(default)显式重置；次序与实际五槽绑定一致。
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialTextureCoordinates {
    pub base_color: Option<TextureUvTransform>,
    pub normal: Option<TextureUvTransform>,
    pub metallic_roughness: Option<TextureUvTransform>,
    pub occlusion: Option<TextureUvTransform>,
    pub emissive: Option<TextureUvTransform>,
}
impl MaterialTextureCoordinates {
    /// base/normal/MR/AO/emissive固定次序，保留None。
    pub fn slots(self) -> [Option<TextureUvTransform>; 5] {
        [
            self.base_color,
            self.normal,
            self.metallic_roughness,
            self.occlusion,
            self.emissive,
        ]
    }
    /// 从同一固定次序重建，不把显式重置改为继承。
    pub fn from_slots(
        [base_color, normal, metallic_roughness, occlusion, emissive]: [Option<TextureUvTransform>;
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
    /// 基础材质未指定槽使用UV0/identity。
    pub fn resolved(self) -> [TextureUvTransform; 5] {
        self.slots().map(Option::unwrap_or_default)
    }
    /// 所有槽均未指定时兼容原序列化布局。
    pub fn is_empty(&self) -> bool {
        self.slots().iter().all(Option::is_none)
    }
    /// 只覆盖Some槽，显式缺省值也覆盖父值。
    pub fn apply_overrides(&mut self, source: Self) {
        *self = Self::from_slots(core::array::from_fn(|i| {
            source.slots()[i].or(self.slots()[i])
        }));
    }
    /// 严格校验所有作者描述；不依赖是否当前绑定某图片。
    pub fn validate(&self) -> XorResult<()> {
        for value in self.slots().into_iter().flatten() {
            value.validate()?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests;
