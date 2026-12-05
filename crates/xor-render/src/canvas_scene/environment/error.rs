//! 标量或HDR选择无效必须显式拒绝；禁止静默回退或修改NaN为默认值。
use std::{error::Error, fmt};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasEnvironmentError {
    NonFiniteRotation,
    ZeroRotation,
    InvalidIntensity,
    MissingHdrAsset,
    InvalidAssetKey,
    InvalidMaxLod,
    InvalidFog(super::CanvasFogError),
    InvalidWeather(&'static str),
}
impl CanvasEnvironmentError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::NonFiniteRotation => "环境旋转必须为有限四元数",
            Self::ZeroRotation => "环境旋转四元数不能全零",
            Self::InvalidIntensity => "环境强度必须有限且在0..65504范围",
            Self::MissingHdrAsset => "HdrIbl模式必须指定环境资产",
            Self::InvalidAssetKey => "环境资产namespace/key必须非空",
            Self::InvalidFog(error) => error.0,
            Self::InvalidWeather(reason) => reason,
            Self::InvalidMaxLod => "环境max_lod必须为有限非负值",
        }
    }
}
impl fmt::Display for CanvasEnvironmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason())
    }
}
impl Error for CanvasEnvironmentError {}
