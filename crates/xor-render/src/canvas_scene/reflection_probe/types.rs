//! 作者影响体积也作为首层视差代理体积；尺寸、offset都是局部世界单位。
use super::CanvasReflectionProbeError;
use crate::{canvas_scene::CanvasLayerMask, production::EnvironmentAssetKey};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CanvasReflectionProbeVolume {
    Box { half_extents: [f32; 3] },
    Sphere { radius: f32 },
}

impl Default for CanvasReflectionProbeVolume {
    fn default() -> Self {
        Self::Box {
            half_extents: [10.0; 3],
        }
    }
}

/// 静态指定HDR源；enabled不表示该源已在实际GPU完成Cook。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(
    bound(deserialize = "Coordinate: serde::Deserialize<'de>"),
    deny_unknown_fields
)]
pub struct CanvasSceneReflectionProbe<Coordinate = f32> {
    pub id: String,
    #[serde(default)]
    pub enabled: bool,
    pub asset_key: Option<EnvironmentAssetKey>,
    /// f64场景必须在同CanvasWorldFrame中先减origin再转f32。
    pub position: [Coordinate; 3],
    /// xyzw；同照明环境规则，以f64规范化任意非零有限四元数。
    #[serde(default = "identity_rotation")]
    pub rotation: [f32; 4],
    #[serde(default)]
    pub capture_offset: [f32; 3],
    #[serde(default)]
    pub volume: CanvasReflectionProbeVolume,
    #[serde(default = "one")]
    pub blend_distance: f32,
    #[serde(default = "one")]
    pub intensity: f32,
    /// 筛选物件lighting_layers，与相机可见层独立。
    #[serde(default = "CanvasLayerMask::default_light")]
    pub receiver_mask: CanvasLayerMask,
}

impl<Coordinate: Default> Default for CanvasSceneReflectionProbe<Coordinate> {
    fn default() -> Self {
        Self {
            id: String::new(),
            enabled: false,
            asset_key: None,
            position: std::array::from_fn(|_| Coordinate::default()),
            rotation: identity_rotation(),
            capture_offset: [0.0; 3],
            volume: CanvasReflectionProbeVolume::default(),
            blend_distance: 1.0,
            intensity: 1.0,
            receiver_mask: CanvasLayerMask::ALL,
        }
    }
}

impl CanvasSceneReflectionProbe {
    /// 冷构造仍通过唯一作者门；不查磁盘、不创建GPU资源。
    pub fn assigned_hdr(
        id: impl Into<String>,
        key: EnvironmentAssetKey,
        volume: CanvasReflectionProbeVolume,
    ) -> Result<Self, CanvasReflectionProbeError> {
        let value = Self {
            id: id.into(),
            enabled: true,
            asset_key: Some(key),
            volume,
            ..Self::default()
        };
        value.validate()?;
        Ok(value)
    }

    /// 局部点变换；逆旋转复用原环境规则，不另建矩阵权威。
    pub fn world_to_probe_rows(&self) -> Result<[[f32; 4]; 3], CanvasReflectionProbeError> {
        self.validate()?;
        let mut rows = crate::canvas_scene::CanvasSceneEnvironment {
            rotation_xyzw: self.rotation,
            ..Default::default()
        }
        .world_to_environment_rows()
        .map_err(|_| CanvasReflectionProbeError::new("旋转无法规范化"))?;
        for row in &mut rows {
            let translation = -row[..3]
                .iter()
                .zip(self.position)
                .map(|(&a, b)| f64::from(a) * f64::from(b))
                .sum::<f64>();
            let narrowed = translation as f32;
            if !narrowed.is_finite() {
                return Err(CanvasReflectionProbeError::new(
                    "局部中心变换超出f32表达范围",
                ));
            }
            row[3] = narrowed;
        }
        Ok(rows)
    }
}

impl<Coordinate> CanvasSceneReflectionProbe<Coordinate> {
    /// 保留同一作者身份与体积，仅替换源坐标表示。
    pub fn with_position<Next>(self, position: [Next; 3]) -> CanvasSceneReflectionProbe<Next> {
        CanvasSceneReflectionProbe {
            id: self.id,
            enabled: self.enabled,
            asset_key: self.asset_key,
            position,
            rotation: self.rotation,
            capture_offset: self.capture_offset,
            volume: self.volume,
            blend_distance: self.blend_distance,
            intensity: self.intensity,
            receiver_mask: self.receiver_mask,
        }
    }
}

const fn identity_rotation() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}
const fn one() -> f32 {
    1.0
}
