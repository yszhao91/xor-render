//! 把天文位置安装到同一作者天空；手调方向灯只决定球面朝向，不取代月球轨道。
use super::{CanvasWeather, CanvasWeatherSun};
use crate::canvas_scene::{
    evaluate_lunar_direction, evaluate_solar_direction, CanvasSolarParameters,
};
use rcmg_core::Quat;
use rcmg_game::Vec3;
fn vec(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}
impl CanvasWeatherSun {
    /// 保持手调方向灯的初始方向，把天文天空按同一刚体旋转对齐；地理太阳原样使用。
    pub fn bind(
        slot: usize,
        light_id: String,
        authored_lux: f32,
        clock: CanvasSolarParameters,
        ray: [f32; 3],
        geographic: bool,
    ) -> Result<Self, &'static str> {
        let initial = vec(evaluate_solar_direction(clock)?.ray_direction);
        let desired = vec(ray);
        let rotation = if geographic {
            None
        } else {
            let dot = initial.dot(desired).clamp(-1., 1.);
            let axis = initial.cross(desired);
            let q = if dot < -0.99999 {
                let basis = if initial.x.abs() < 0.8 {
                    Vec3::new(1., 0., 0.)
                } else {
                    Vec3::new(0., 1., 0.)
                };
                Quat::from_axis_angle(initial.cross(basis).normalize(), std::f32::consts::PI)
            } else {
                Quat::from_xyzw(axis.x, axis.y, axis.z, 1. + dot).normalize()
            };
            Some([q.x, q.y, q.z, q.w])
        };
        Ok(Self {
            slot,
            light_id,
            authored_lux,
            solar: Some(clock),
            sky_rotation_xyzw: rotation,
        })
    }
}
impl CanvasWeather {
    /// 冷装配预存静态天文帧，冻结太阳时钟时移云、雨或音频更新不重算月球轨道。
    pub fn initialize_celestial(&mut self) -> Result<(), &'static str> {
        let (sun, moon, phase) = self.ephemeris(0.)?;
        // 手调光在起点维持作者的原始f32方向。
        if self
            .sun
            .as_ref()
            .and_then(|b| b.sky_rotation_xyzw)
            .is_none()
        {
            self.cloud.sun_direction_world = sun;
        }
        self.cloud.moon_direction_world = moon;
        self.cloud.moon_illuminated_fraction = phase;
        Ok(())
    }
    pub(super) fn celestial_at(&self, seconds: f64) -> ([f32; 3], [f32; 3], f32) {
        if self.day_length_seconds == 0. || seconds == 0. {
            return (
                self.cloud.sun_direction_world,
                self.cloud.moon_direction_world,
                self.cloud.moon_illuminated_fraction,
            );
        }
        self.ephemeris(seconds / self.day_length_seconds)
            .expect("天气日期及宿主时间已在装配时验证")
    }
    fn ephemeris(&self, days: f64) -> Result<([f32; 3], [f32; 3], f32), &'static str> {
        let clock = self
            .sun
            .as_ref()
            .and_then(|s| s.solar)
            .unwrap_or_default()
            .after_solar_days(days)?;
        let align = |direction: [f32; 3]| {
            if let Some([x, y, z, w]) = self.sun.as_ref().and_then(|s| s.sky_rotation_xyzw) {
                let rotated = Quat::from_xyzw(x, y, z, w).mul_vec3(vec(direction));
                [rotated.x, rotated.y, rotated.z]
            } else {
                direction
            }
        };
        let sun = evaluate_solar_direction(clock)?.ray_direction.map(|v| -v);
        let moon = evaluate_lunar_direction(clock)?;
        Ok((
            align(sun),
            align(moon.direction_world),
            moon.illuminated_fraction,
        ))
    }
}
