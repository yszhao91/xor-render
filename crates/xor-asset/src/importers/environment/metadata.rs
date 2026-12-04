//! 编码相对radiance元数据；EXPOSURE仅保留，不重复除乘，不宣称绝对光度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentColorimetry {
    AssumedLinearRec709D65,
    DeclaredLinearRec709D65,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentRadianceUnit {
    EncodedRelativeRadiance,
}
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentMetadata {
    pub(super) colorimetry: EnvironmentColorimetry,
    pub(super) exposure_values: Vec<f64>,
    pub(super) exposure_encoded: Vec<String>,
    pub(super) exposure_product: f64,
    pub(super) declared_primaries: Option<[f64; 8]>,
}
impl Default for EnvironmentMetadata {
    fn default() -> Self {
        Self {
            colorimetry: EnvironmentColorimetry::AssumedLinearRec709D65,
            exposure_values: Vec::new(),
            exposure_encoded: Vec::new(),
            exposure_product: 1.0,
            declared_primaries: None,
        }
    }
}
impl EnvironmentMetadata {
    /// 冷公开构造与wire预检共用元数据不变量；不再次应用曝光。
    pub fn validate(&self) -> Result<(), super::EnvironmentImportError> {
        super::codec::validate_metadata(self)
    }
    /// checked动态Vec/String容量；同一个不可变metadata owner只能计费一次。
    pub fn dynamic_capacity_bytes(&self) -> Result<u64, super::EnvironmentImportError> {
        super::codec::metadata_dynamic_capacity_bytes(self)
    }
    /// 本版本固定RGBE/线性Rec709-D65/编码相对radiance解释，版本变更须改内容身份。
    pub fn payload_version(&self) -> u32 {
        1
    }
    pub fn colorimetry(&self) -> EnvironmentColorimetry {
        self.colorimetry
    }
    pub fn radiance_unit(&self) -> EnvironmentRadianceUnit {
        EnvironmentRadianceUnit::EncodedRelativeRadiance
    }
    pub fn exposure_values(&self) -> &[f64] {
        &self.exposure_values
    }
    pub fn exposure_encoded(&self) -> &[String] {
        &self.exposure_encoded
    }
    pub fn exposure_product(&self) -> f64 {
        self.exposure_product
    }
    pub fn declared_primaries(&self) -> Option<[f64; 8]> {
        self.declared_primaries
    }
    pub fn color_correction(&self) -> [f64; 3] {
        [1.0; 3]
    }
}
