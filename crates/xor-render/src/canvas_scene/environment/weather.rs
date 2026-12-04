//! 天气作者端点与共同投影。预设是可编辑的艺术控制，湿度和覆盖没有隐式积累器。
use super::{CanvasAtmosphere, CanvasHeightFog, CanvasWeatherState};
use crate::canvas_scene::{CanvasSceneLight, CanvasSceneSnapshot, CanvasSolarParameters};
use std::sync::Arc;
/// 发布的稳定作者输入。每次按绝对模拟时间求值，暂停、重启与固定步回放都不会累计漂移。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, try_from = "super::weather_wire::WeatherWire")]
pub struct CanvasWeather {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::forecast::serialize_source"
    )]
    pub forecast: Option<Arc<super::CanvasWeatherForecast>>,
    /// 晴空时满月方向光照度（lux）。旧项目省略时沿用原方向灯裁剪后的基准。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_moon_lux: Option<f32>,
    /// 新月与满月的方向光照度比，范围0..1；默认新月无直射。
    #[serde(default, skip_serializing_if = "is_zero_ratio")]
    pub new_moon_light_ratio: f32,
    pub from: CanvasWeatherState,
    pub to: CanvasWeatherState,
    pub transition_seconds: f64,
    pub day_length_seconds: f64,
    pub cloud: CanvasAtmosphere,
    pub sun: Option<CanvasWeatherSun>,
    pub ambient_intensity: f32,
    pub base_fog: Option<CanvasHeightFog>,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasWeatherSun {
    pub slot: usize,
    pub light_id: String,
    pub authored_lux: f32,
    pub solar: Option<CanvasSolarParameters>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky_rotation_xyzw: Option<[f32; 4]>,
}
fn is_zero_ratio(value: &f32) -> bool {
    *value == 0.
}
impl CanvasWeather {
    pub const DEFAULT_FULL_MOON_LUX: f32 = 0.25;
    pub fn validate(&self) -> Result<(), &'static str> {
        if let Some(f) = &self.forecast {
            f.validate_binding(
                self.from,
                self.sun.as_ref().and_then(|b| b.solar).unwrap_or_default(),
                self.day_length_seconds,
            )?;
        }
        if self.full_moon_lux.is_some_and(|v| !v.is_finite() || v < 0.)
            || !(0.0..=1.).contains(&self.new_moon_light_ratio)
        {
            return Err("满月照度须为有限非负lux，新月照度比须在0..1");
        }
        self.from.validate()?;
        self.to.validate()?;
        self.cloud.validate()?;
        if !(0.0..=31_536_000.).contains(&self.transition_seconds)
            || !(0.0..=31_536_000.).contains(&self.day_length_seconds)
            || (self.day_length_seconds > 0. && self.day_length_seconds < 1.)
        {
            return Err("天气过渡秒数或昼夜周期无效（周期为零或至少一秒）");
        }
        if !(0.0..=65504.).contains(&self.ambient_intensity) {
            return Err("天气环境照明强度无效");
        }
        if let Some(fog) = &self.base_fog {
            fog.validate().map_err(|e| e.0)?;
        }
        if let Some(sun) = &self.sun {
            if sun.light_id.is_empty() || !sun.authored_lux.is_finite() || sun.authored_lux < 0. {
                return Err("天气主方向灯身份或照度无效");
            }
            if let Some(q) = sun.sky_rotation_xyzw {
                let n = q.iter().map(|x| x * x).sum::<f32>();
                if !n.is_finite() || (n - 1.).abs() > 1e-4 {
                    return Err("天气手调天空旋转必须为单位四元数");
                }
            }
            if let Some(p) = sun.solar {
                p.validate()?;
            }
        }
        Ok(())
    }
    /// 按绝对模拟时刻求值；对超出预报可求范围的冷跳转提供显式反馈。
    pub fn state_at(&self, seconds: f64) -> Result<CanvasWeatherState, &'static str> {
        if let Some(f) = &self.forecast {
            return Ok(f.sample(seconds)?.state);
        }
        Self::validate_time(seconds)?;
        Ok(self.single_state(seconds))
    }
    fn validate_time(seconds: f64) -> Result<(), &'static str> {
        if !seconds.is_finite() || seconds < 0. {
            Err("天气时间必须是非负有限秒数")
        } else {
            Ok(())
        }
    }
    fn single_state(&self, elapsed: f64) -> CanvasWeatherState {
        if self.transition_seconds == 0. {
            self.from
        } else {
            self.from.mix(
                self.to,
                (elapsed / self.transition_seconds).clamp(0., 1.) as f32,
            )
        }
    }
    /// 雷光和雷声共用绝对时间的首闪序号；跨帧及在途预报回拨均不丢失身份。
    pub fn latest_lightning(&self, seconds: f64) -> Result<Option<u64>, &'static str> {
        if let Some(f) = &self.forecast {
            return f.latest_lightning(seconds);
        }
        Self::validate_time(seconds)?;
        if seconds < 4. {
            return Ok(None);
        }
        let mut last = ((seconds - 4.) / 12.).floor();
        if self.transition_seconds > 0. && self.to.lightning == 0. {
            last = last.min(((self.transition_seconds - 4.) / 12.).ceil() - 1.);
        }
        if last < 0. {
            return Ok(None);
        }
        let id = last as u64;
        Ok((self.single_state(4. + 12. * id as f64).lightning > 0.).then_some(id))
    }
    /// 每个十二秒窗口内两次短闪，时间直接取宿主，回放与暂停可复现。
    fn lightning_flash(strength: f32, seconds: f64) -> f32 {
        if strength == 0. {
            return 0.;
        }
        let t = seconds.rem_euclid(12.);
        let pulse = |start: f64, width: f64| (1. - ((t - start) / width).abs()).max(0.) as f32;
        strength * (pulse(4., 0.11) + 0.65 * pulse(4.27, 0.16))
    }
    /// 渲染与声音可从同一作者和绝对时间获取相同的降水、米制风与闪光。
    pub fn atmosphere_at(&self, seconds: f64) -> Result<CanvasAtmosphere, &'static str> {
        let (s, correction) = self.sample_weather(seconds)?;
        Ok(self.atmosphere(s, seconds, correction))
    }
    fn sample_weather(&self, seconds: f64) -> Result<(CanvasWeatherState, f64), &'static str> {
        Self::validate_time(seconds)?;
        if let Some(f) = &self.forecast {
            let sample = f.sample(seconds)?;
            return Ok((
                sample.state,
                f64::from(sample.state.wind) * seconds - sample.integrated_wind,
            ));
        }
        let s = self.single_state(seconds);
        let correction =
            0.5 * seconds.min(self.transition_seconds) * f64::from(s.wind - self.from.wind);
        Ok((s, correction))
    }
    fn atmosphere(&self, s: CanvasWeatherState, seconds: f64, correction: f64) -> CanvasAtmosphere {
        let (sun, moon, phase) = self.celestial_at(seconds);
        let cloud_wind_offset_xz_m = self
            .cloud
            .wind_xz_mps
            .map(|v| CanvasAtmosphere::centered_phase_m(f64::from(v) * correction));
        CanvasAtmosphere {
            sun_direction_world: sun,
            moon_direction_world: moon,
            moon_illuminated_fraction: phase,
            cloud_coverage: s.cloud_coverage,
            cloud_wind_offset_xz_m,
            wind_xz_mps: self.cloud.wind_xz_mps.map(|v| v * s.wind),
            rain: s.rain,
            snow: s.snow,
            wetness: s.wetness,
            snow_cover: s.snow_cover,
            dust: s.dust,
            dust_cover: s.dust_cover,
            lightning_flash: CanvasWeather::lightning_flash(s.lightning, seconds),
            ..self.cloud
        }
    }
    /// 检查打包引用及其指向的真实灯类型，防止失配槽写入其他对象。
    pub fn validate_sun(&self, lights: &[CanvasSceneLight]) -> Result<(), &'static str> {
        if self.sun.as_ref().is_some_and(|sun| {
            !lights.get(sun.slot).is_some_and(|l| {
                l.id == sun.light_id && l.kind == crate::canvas_scene::CanvasLightKind::Directional
            })
        }) {
            return Err("天气主光的稳定身份、槽或方向灯类型不匹配");
        }
        Ok(())
    }
    pub fn apply_light(&self, sky: &CanvasAtmosphere, lights: &mut [CanvasSceneLight]) -> bool {
        let Some(binding) = &self.sun else {
            return false;
        };
        let Some(light) = lights.get_mut(binding.slot).filter(|l| {
            l.id == binding.light_id && l.kind == crate::canvas_scene::CanvasLightKind::Directional
        }) else {
            return false;
        };
        // 同一方向灯和CSM随可见天体切换；月相、地平线和云层衰减均不能增加满月作者照度。
        let day = sky.sun_direction_world[1] > 0.;
        let body = if day {
            sky.sun_direction_world
        } else {
            sky.moon_direction_world
        };
        let ray = body.map(|v| -v);
        let enabled = body[1] > 0.;
        let clear = if day {
            binding.authored_lux
        } else {
            let full = self
                .full_moon_lux
                .unwrap_or_else(|| binding.authored_lux.min(Self::DEFAULT_FULL_MOON_LUX));
            let phase = sky.moon_illuminated_fraction.powi(2);
            full * (self.new_moon_light_ratio + (1. - self.new_moon_light_ratio) * phase)
        };
        // 有空间云影时由GPU沿光线采样透射；没有空间遮挡的权重才采用全域估计。
        let cloud_transmission = 1. - 0.75 * sky.cloud_coverage * (1. - sky.cloud_shadow_strength);
        let intensity = clear * (body[1] * 10.).clamp(0., 1.) * cloud_transmission;
        let changed =
            light.direction != ray || light.enabled != enabled || light.intensity != intensity;
        light.direction = ray;
        light.enabled = enabled;
        light.intensity = intensity;
        changed
    }
}
impl CanvasSceneSnapshot {
    /// 绘制、编辑预览与运行时共用同一太阳、雾及天气端点投影。
    pub fn resolve_weather(&mut self, seconds: f64) -> Result<bool, &'static str> {
        let Some(w) = self.environment.weather.as_ref().map(Arc::clone) else {
            return Ok(false);
        };
        let (s, wind_correction) = w.sample_weather(seconds)?;
        let a = w.atmosphere(s, seconds, wind_correction);
        let sun = a.sun_direction_world;
        let intensity = w.ambient_intensity
            * (0.12 + 0.88 * (sun[1] * 8. + 0.5).clamp(0., 1.))
            * (1. - 0.35 * s.cloud_coverage);
        let fog = if s.fog == 0. && s.dust == 0. {
            w.base_fog.clone()
        } else {
            let mut f = w.base_fog.clone().unwrap_or_default();
            // 1/衰减距离是消光系数(m^-1)，晴空到天气介质按密度相加。
            let base = w
                .base_fog
                .as_ref()
                .map_or(0., |f| 1. / f.attenuation_distance_m);
            let dust = s.dust / 190.;
            let total = base + s.fog / 350. + dust;
            f.attenuation_distance_m = (1. / total).clamp(0.01, 1e6);
            if dust > 0. {
                let fraction = dust / total;
                for (channel, tint) in f.color_linear.iter_mut().zip([0.62, 0.39, 0.19]) {
                    *channel += fraction * (tint - *channel);
                }
            }
            Some(f)
        };
        let light = w.apply_light(&a, &mut self.lights);
        let changed = light
            || self.environment.atmosphere != Some(a)
            || self.environment.intensity != intensity
            || self.environment.fog != fog;
        self.environment.atmosphere = Some(a);
        self.environment.intensity = intensity;
        self.environment.fog = fog;
        Ok(changed)
    }
}
