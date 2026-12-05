//! 照明环境的独立标量输入；默认Preview保持旧场景兼容，背景仍由既有预览管线绘制。
mod atmosphere;
mod shelter;
pub use shelter::{
    CanvasShelterShape, CanvasShelterVolume, CanvasWeatherExposure, CanvasWeatherPortal,
    CanvasWeatherShelter,
};
mod cloud;
mod moon;
pub use moon::CanvasMoonTextures;
mod weather_report;
mod weather_state;
pub use weather_report::CanvasWeatherReport;
pub use weather_state::CanvasWeatherState;
mod forecast;
pub use forecast::{
    CanvasForecastConfig, CanvasForecastPreset, CanvasForecastWindow, CanvasWeatherForecast,
};
mod celestial;
mod weather;
mod weather_wire;
pub use atmosphere::CanvasAtmosphere;
pub use weather::{CanvasWeather, CanvasWeatherSun};
mod error;
mod fog;
mod input;
mod rotation;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod weather_tests;
pub use error::CanvasEnvironmentError;
pub use fog::{CanvasFogError, CanvasHeightFog};
pub use input::{CanvasSceneEnvironment, CanvasSceneEnvironmentUpdate, EnvironmentMode};
