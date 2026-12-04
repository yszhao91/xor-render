//! 归一化天气端点与过渡插值。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasWeatherState {
    pub cloud_coverage: f32,
    pub rain: f32,
    pub snow: f32,
    pub fog: f32,
    pub wind: f32,
    pub wetness: f32,
    pub snow_cover: f32,
    #[serde(default)]
    pub dust: f32,
    #[serde(default)]
    pub dust_cover: f32,
    pub lightning: f32,
}
impl CanvasWeatherState {
    pub const CLEAR: Self = Self {
        cloud_coverage: 0.,
        rain: 0.,
        snow: 0.,
        fog: 0.,
        wind: 0.,
        wetness: 0.,
        snow_cover: 0.,
        dust: 0.,
        dust_cover: 0.,
        lightning: 0.,
    };
    pub fn validate(&self) -> Result<(), &'static str> {
        if [
            self.cloud_coverage,
            self.rain,
            self.snow,
            self.fog,
            self.wind,
            self.wetness,
            self.snow_cover,
            self.dust,
            self.dust_cover,
            self.lightning,
        ]
        .iter()
        .all(|v| (0.0..=1.0).contains(v))
        {
            Ok(())
        } else {
            Err("天气预设所有权重必须在0..1")
        }
    }
    pub(super) fn mix(self, end: Self, t: f32) -> Self {
        if t == 0. {
            return self;
        }
        if t == 1. {
            return end;
        }
        let m =
            |a: f32, b: f32| (f64::from(a) + (f64::from(b) - f64::from(a)) * f64::from(t)) as f32;
        Self {
            cloud_coverage: m(self.cloud_coverage, end.cloud_coverage),
            rain: m(self.rain, end.rain),
            snow: m(self.snow, end.snow),
            fog: m(self.fog, end.fog),
            wind: m(self.wind, end.wind),
            wetness: m(self.wetness, end.wetness),
            snow_cover: m(self.snow_cover, end.snow_cover),
            dust: m(self.dust, end.dust),
            dust_cover: m(self.dust_cover, end.dust_cover),
            lightning: m(self.lightning, end.lightning),
        }
    }
}
