//! 后端无关的逐视图距离政策；默认不改变既有场景或CAD工具的可见性。

/// Scene3D/Game的显式距离筛选，距离采用场景世界单位。
///
/// 不透明/Mask由GPU依据世界AABB最近距离剔除，Blend复用既有透明排序子集筛选。
/// 有序工具高亮不受此表面政策影响；独立阴影来源保留。
/// 这是距离上限，不提供HLOD替换、渐隐或滞回。CAD及未启用GPU可见性的宿主会拒绝开启。
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub enum CanvasVisibilityDistance {
    #[default]
    Disabled,
    /// 必须有限且严格大于零；边界上的AABB保持可见。
    MaxDistance(f32),
}

/// 非法距离不会被夹值为另一个作者政策，也不会静默变为关闭。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasVisibilityDistanceError;

impl std::fmt::Display for CanvasVisibilityDistanceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("可见距离必须是有限且严格大于零的世界单位数值")
    }
}

impl std::error::Error for CanvasVisibilityDistanceError {}

impl CanvasVisibilityDistance {
    /// 高精度工具输入先验证原值，再检查窄化；溢出和归零不能被接受。
    pub fn from_world_units(value: f64) -> Result<Self, CanvasVisibilityDistanceError> {
        if !value.is_finite() || value <= 0.0 {
            return Err(CanvasVisibilityDistanceError);
        }
        let result = Self::MaxDistance(value as f32);
        result.validate()?;
        Ok(result)
    }

    /// 公开字段和直接Rust构造也必须在实际帧预检时执行同一验证。
    pub fn validate(self) -> Result<(), CanvasVisibilityDistanceError> {
        match self {
            Self::Disabled => Ok(()),
            Self::MaxDistance(value) if value.is_finite() && value > 0.0 => Ok(()),
            Self::MaxDistance(_) => Err(CanvasVisibilityDistanceError),
        }
    }

    /// 返回明确的作者上限；None表示关闭，并非自动选择一个默认距离。
    pub fn max_distance(self) -> Option<f32> {
        match self {
            Self::Disabled => None,
            Self::MaxDistance(value) => Some(value),
        }
    }

    pub(crate) fn is_disabled(&self) -> bool {
        matches!(self, Self::Disabled)
    }
}

impl<'de> serde::Deserialize<'de> for CanvasVisibilityDistance {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        enum WireDistance {
            Disabled,
            MaxDistance(f32),
        }
        let value = match <WireDistance as serde::Deserialize>::deserialize(deserializer)? {
            WireDistance::Disabled => Self::Disabled,
            WireDistance::MaxDistance(value) => Self::MaxDistance(value),
        };
        value.validate().map_err(serde::de::Error::custom)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_policy_preserves_defaults_and_rejects_invalid_narrowing() {
        assert_eq!(
            CanvasVisibilityDistance::default(),
            CanvasVisibilityDistance::Disabled
        );
        for value in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MAX, 1.0e-60] {
            assert!(CanvasVisibilityDistance::from_world_units(value).is_err());
        }
        for value in [f32::MIN_POSITIVE as f64, 1.0, f32::MAX as f64] {
            let policy = CanvasVisibilityDistance::from_world_units(value).unwrap();
            let bytes = serde_json::to_vec(&policy).unwrap();
            assert_eq!(
                serde_json::from_slice::<CanvasVisibilityDistance>(&bytes).unwrap(),
                policy
            );
        }
        assert!(
            serde_json::from_str::<CanvasVisibilityDistance>(r#"{"MaxDistance":-1.0}"#).is_err()
        );
    }
}
