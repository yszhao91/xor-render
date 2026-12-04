//! 作者存在与数值域分开验证；显式零或仅纹理仍不能附着到Unlit。
use super::MaterialParameters;
impl MaterialParameters {
    pub(super) fn validate_surface_layers(self) -> Result<(), &'static str> {
        if !(0.0..=1.0).contains(&self.anisotropy[0])
            || ![0., 1., 2., 3.].contains(&self.anisotropy[3])
            || self.sheen.iter().any(|v| !(0.0..=1.0).contains(v))
        {
            return Err("各向异性/Sheen参数域或声明位不合法");
        }
        let norm =
            self.anisotropy[1] * self.anisotropy[1] + self.anisotropy[2] * self.anisotropy[2];
        if (self.anisotropy[3] as u32 & 1) != 0 && (norm - 1.).abs() > 1e-5 {
            return Err("各向异性旋转必须是单位cos/sin对");
        }
        if self.flags[0] > 0.5 && self.anisotropy[3] != 0. {
            return Err("unlit不能同时声明各向异性或Sheen");
        }
        Ok(())
    }
}
