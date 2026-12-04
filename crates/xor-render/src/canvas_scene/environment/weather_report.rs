//! 查询给定模拟时刻的实际天气和自动预报；按需生成，不进入渲染热路径。
use super::{CanvasForecastWindow, CanvasWeather, CanvasWeatherState};

#[derive(Debug, serde::Serialize)]
pub struct CanvasWeatherReport<'a> {
    pub sample_seconds: f64,
    pub state: CanvasWeatherState,
    /// 仅自动预报具有带时间边界的区间。起始晴空的 target 为空。
    pub current: Option<CanvasForecastWindow<'a>>,
    pub next: Vec<CanvasForecastWindow<'a>>,
}

impl CanvasWeather {
    /// 编辑器和离线输出查询同一时刻、同一随机流，不推进游戏时间。
    pub fn report_at(&self, seconds: f64) -> Result<CanvasWeatherReport<'_>, &'static str> {
        let state = self.state_at(seconds)?;
        let (current, next) = match &self.forecast {
            Some(forecast) => {
                let (current, next) = forecast.windows_at(seconds)?;
                (Some(current), next)
            }
            None => (None, Vec::new()),
        };
        Ok(CanvasWeatherReport {
            sample_seconds: seconds,
            state,
            current,
            next,
        })
    }
}
