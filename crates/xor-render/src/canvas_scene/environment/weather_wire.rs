//! 持久配方只序列化一次太阳时钟与起始天气。读包时用同一作者绑定预报索引。
use super::{
    CanvasAtmosphere, CanvasForecastConfig, CanvasForecastPreset, CanvasHeightFog, CanvasWeather,
    CanvasWeatherForecast, CanvasWeatherState, CanvasWeatherSun,
};
use std::sync::Arc;
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WeatherWire {
    #[serde(default)]
    full_moon_lux: Option<f32>,
    #[serde(default)]
    new_moon_light_ratio: f32,
    from: CanvasWeatherState,
    to: CanvasWeatherState,
    transition_seconds: f64,
    day_length_seconds: f64,
    cloud: CanvasAtmosphere,
    sun: Option<CanvasWeatherSun>,
    ambient_intensity: f32,
    base_fog: Option<CanvasHeightFog>,
    #[serde(default)]
    forecast: Option<ForecastSource>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ForecastSource {
    config: CanvasForecastConfig,
    presets: Vec<CanvasForecastPreset>,
}
impl TryFrom<WeatherWire> for CanvasWeather {
    type Error = &'static str;
    fn try_from(w: WeatherWire) -> Result<Self, Self::Error> {
        let mut p = Self {
            full_moon_lux: w.full_moon_lux,
            new_moon_light_ratio: w.new_moon_light_ratio,
            from: w.from,
            to: w.to,
            transition_seconds: w.transition_seconds,
            day_length_seconds: w.day_length_seconds,
            cloud: w.cloud,
            sun: w.sun,
            ambient_intensity: w.ambient_intensity,
            base_fog: w.base_fog,
            forecast: None,
        };
        if let Some(forecast) = w.forecast {
            p.forecast = Some(Arc::new(CanvasWeatherForecast::new(
                forecast.config,
                forecast.presets,
                p.from,
                p.sun.as_ref().and_then(|s| s.solar).unwrap_or_default(),
                p.day_length_seconds,
            )?));
        }
        p.validate()?;
        Ok(p)
    }
}
