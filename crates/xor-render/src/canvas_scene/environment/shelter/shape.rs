//! 尺寸和过渡带在作者局部坐标使用米；世界中心为f64，先相减再旋转和缩放。
use rcmg_core::Quat;
use rcmg_game::Vec3;
use serde::{Deserialize, Serialize};
type Bounds = ([f64; 3], [f64; 3]);
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum CanvasShelterShape {
    Box {
        half_extents_m: [f32; 3],
    },
    Sphere {
        radius_m: f32,
    },
    /// 半高包含两个球冠，轴为Xor局部Y。
    Capsule {
        radius_m: f32,
        half_height_m: f32,
    },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasShelterVolume {
    pub center_m: [f64; 3],
    pub rotation_xyzw: [f32; 4],
    pub scale: [f32; 3],
    pub shape: CanvasShelterShape,
    pub blend_radius_m: f32,
    pub exposure: f32,
    pub affects_listener: bool,
    pub blocks_weather: bool,
    /// 体内动态天空间接光的无量纲可见度 [0,1]，与降水和听者曝光独立。
    #[serde(default = "open_sky", skip_serializing_if = "is_open_sky")]
    pub sky_visibility: f32,
}
fn open_sky() -> f32 {
    1.
}
fn is_open_sky(value: &f32) -> bool {
    *value == open_sky()
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasWeatherPortal {
    pub id: String,
    pub forward_world: [f32; 3],
    pub center_m: [f64; 3],
    pub range_m: f32,
    pub falloff_exponent: f32,
    pub directional: f32,
    pub global: f32,
}
impl CanvasShelterShape {
    pub(crate) fn parameters(self) -> (u32, [f32; 3]) {
        match self {
            Self::Box { half_extents_m } => (0, half_extents_m),
            Self::Sphere { radius_m } => (1, [radius_m; 3]),
            Self::Capsule {
                radius_m,
                half_height_m,
            } => (2, [radius_m, half_height_m, radius_m]),
        }
    }
}
impl CanvasShelterVolume {
    pub(super) fn affects_surface(&self) -> bool {
        self.blocks_weather || self.sky_visibility < 1.
    }
    fn rotation(&self) -> Quat {
        let [x, y, z, w] = self.rotation_xyzw;
        Quat::from_xyzw(x, y, z, w).normalize()
    }
    pub(super) fn bounds(&self) -> Result<Bounds, &'static str> {
        let (_, half) = self.shape.parameters();
        if !self.center_m.iter().all(|v| v.is_finite())
            || self
                .scale
                .iter()
                .any(|v| !v.is_finite() || !v.recip().is_finite())
            || (self.rotation_xyzw.iter().map(|v| v * v).sum::<f32>() - 1.).abs() > 1e-4
            || self.rotation_xyzw.iter().any(|v| !v.is_finite())
            || half.iter().any(|v| !v.is_finite() || *v <= 0.)
            || matches!(self.shape,CanvasShelterShape::Capsule{radius_m,half_height_m} if half_height_m<radius_m)
            || !self.blend_radius_m.is_finite()
            || self.blend_radius_m < 0.
            || !(0.0..=1.).contains(&self.exposure)
            || !(0.0..=1.).contains(&self.sky_visibility)
        {
            return Err("天气区域形体、姿态、局部尺寸、曝光或天空可见度无效");
        }
        let q = self.rotation();
        let mut extent = [0.; 3];
        for i in 0..3 {
            let mut local = [0.; 3];
            local[i] = half[i] * self.scale[i].abs();
            let a = q * Vec3::new(local[0], local[1], local[2]);
            for (out, e) in extent.iter_mut().zip([a.x, a.y, a.z]) {
                *out += f64::from(e.abs());
            }
        }
        range(self.center_m, extent)
    }
    pub(super) fn exposure_at(&self, world: [f64; 3], interior: f32) -> f32 {
        let d: [f32; 3] = std::array::from_fn(|i| (world[i] - self.center_m[i]) as f32);
        let p = self.rotation().conjugate() * Vec3::new(d[0], d[1], d[2]);
        let p = Vec3::new(
            p.x / self.scale[0],
            p.y / self.scale[1],
            p.z / self.scale[2],
        );
        let distance = match self.shape {
            CanvasShelterShape::Box {
                half_extents_m: [x, y, z],
            } => rcmg_game::volume::sdf::box_sdf(p, Vec3::ZERO, Vec3::new(x, y, z) * 2.),
            CanvasShelterShape::Sphere { radius_m } => {
                rcmg_game::volume::sdf::sphere(p, Vec3::ZERO, radius_m)
            }
            CanvasShelterShape::Capsule {
                radius_m,
                half_height_m,
            } => {
                let line = half_height_m - radius_m;
                rcmg_game::volume::sdf::sphere(
                    p,
                    Vec3::new(0., p.y.clamp(-line, line), 0.),
                    radius_m,
                )
            }
        };
        if distance > 0. {
            return 1.;
        }
        if self.blend_radius_m == 0. {
            return interior;
        }
        1. - (1. - interior) * (-distance / self.blend_radius_m).clamp(0., 1.)
    }
}
impl CanvasWeatherPortal {
    pub(super) fn bounds(&self) -> Result<Bounds, &'static str> {
        if self.id.trim().is_empty()
            || self.id.len() > 2048
            || self.id.chars().any(char::is_control)
            || self.forward_world.iter().any(|v| !v.is_finite())
            || (self.forward_world.iter().map(|v| v * v).sum::<f32>() - 1.).abs() > 1e-4
            || !self.range_m.is_finite()
            || self.range_m <= 0.
            || !self.falloff_exponent.is_finite()
            || self.falloff_exponent <= 0.
            || !(0.0..=1.).contains(&self.directional)
            || !(0.0..=1.).contains(&self.global)
        {
            return Err("天气门窗的采样范围、衰减指数或透过率无效");
        }
        range(self.center_m, [f64::from(self.range_m); 3])
    }
}
fn range(c: [f64; 3], e: [f64; 3]) -> Result<Bounds, &'static str> {
    let lo = std::array::from_fn(|i| c[i] - e[i]);
    let hi = std::array::from_fn(|i| c[i] + e[i]);
    if lo.iter().chain(&hi).all(|v| v.is_finite()) {
        Ok((lo, hi))
    } else {
        Err("天气遮蔽包围盒超出世界数值范围")
    }
}
