//! construction：复用原类型和状态，保留原执行顺序。
use super::*;

impl VolumetricLight {
    /// 创建定向光体积光
    pub fn directional(config: VolumetricLightConfig) -> Self {
        Self {
            light_type: VolumetricLightType::Directional,
            config,
            enabled: true,
        }
    }

    /// 创建点光源体积光
    pub fn point(config: VolumetricLightConfig) -> Self {
        Self {
            light_type: VolumetricLightType::Point,
            config,
            enabled: true,
        }
    }

    /// 创建聚光灯体积光
    pub fn spot(config: VolumetricLightConfig) -> Self {
        Self {
            light_type: VolumetricLightType::Spot,
            config,
            enabled: true,
        }
    }
}
