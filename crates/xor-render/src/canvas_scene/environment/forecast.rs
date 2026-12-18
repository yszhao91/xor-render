//! 场景天气预报由稳定作者编译一次，播放、跳转、声音与未来预报均使用同一索引。
use super::CanvasWeatherState;
use crate::canvas_scene::CanvasSolarParameters;
use std::{collections::HashSet, sync::Arc};
mod cursor;
mod index;
mod table;
#[cfg(test)]
mod tests;
use index::ForecastIndex;

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasForecastConfig {
    /// 按作者顺序循环所有启用的预设，包括季节权重为零的预设。每段持续 min_seconds。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cycle_presets: bool,
    pub seed: u32,
    pub lookahead: u8,
    pub min_seconds: f64,
    pub max_seconds: f64,
    pub transition_fraction: f64,
    /// 相邻预设允许的最大云量差；1表示不限制。
    #[serde(default = "full_cloud_change")]
    pub max_cloud_change: f32,
    #[serde(default)]
    pub separate_rain_snow: bool,
    #[serde(default)]
    pub meteorological_seasons: bool,
}
fn full_cloud_change() -> f32 {
    1.
}
impl CanvasForecastConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=64).contains(&self.lookahead)
            || !self.min_seconds.is_finite()
            || !self.max_seconds.is_finite()
            || self.min_seconds < 1.
            || self.max_seconds < self.min_seconds
            || (self.max_seconds > self.min_seconds
                && self.min_seconds.next_up() > self.max_seconds.next_down())
            || !(0.0..=1.).contains(&self.max_cloud_change)
            || self.max_seconds > 31_536_000.
            || !(0.0..=1.).contains(&self.transition_fraction)
        {
            return Err("预报窗口须为1–64段，天气间隔须为正秒区间，过渡比例须在0..1");
        }
        Ok(())
    }
}
/// 由项目提供的相对概率按春、夏、秋、冬排序。零概率天气不参与该季抽取。
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasForecastPreset {
    pub id: String,
    pub weights: [f64; 4],
    /// 各季概率表中的原始遍历顺序；-1 表示该季表没有该条目，和零权重条目不同。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season_ranks: Option<[i32; 4]>,
    pub state: CanvasWeatherState,
}
impl CanvasForecastPreset {
    pub fn validate(&self) -> Result<(), &'static str> {
        self.state.validate()?;
        if let Some(ranks) = self.season_ranks {
            for (rank, weight) in ranks.into_iter().zip(self.weights) {
                if !(-1..=65535).contains(&rank) || (rank < 0 && weight > 0.) {
                    return Err("天气季表顺序或缺席候选权重无效");
                }
            }
        }
        if self.id.trim().is_empty() || !self.weights.iter().all(|p| p.is_finite() && *p >= 0.) {
            return Err("天气预设身份不能为空，概率权重须为非负有限数");
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    config: CanvasForecastConfig,
    presets: Vec<CanvasForecastPreset>,
    initial: CanvasWeatherState,
    clock: CanvasSolarParameters,
    day_length_seconds: f64,
}
/// 入包只保存稳定配方。还原时重建只读查找表；逐帧和撤销克隆不复制表。
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(try_from = "Recipe")]
pub struct CanvasWeatherForecast {
    recipe: Recipe,
    index: Arc<ForecastIndex>,
}
impl PartialEq for CanvasWeatherForecast {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.index, &other.index) || self.recipe == other.recipe
    }
}
impl serde::Serialize for CanvasWeatherForecast {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(&self.recipe, s)
    }
}
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CanvasForecastWindow<'a> {
    pub starts_at_seconds: f64,
    pub ends_at_seconds: f64,
    /// 起始天气取自环境自身，之后返回目标预设的稳定实体标识。
    pub target: Option<&'a str>,
}
pub(super) struct ForecastSample {
    pub state: CanvasWeatherState,
    pub integrated_wind: f64,
}
pub(super) fn serialize_source<S: serde::Serializer>(
    forecast: &Option<Arc<CanvasWeatherForecast>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeStruct;
    if let Some(p) = forecast {
        let mut s = serializer.serialize_struct("ForecastSource", 2)?;
        s.serialize_field("config", &p.recipe.config)?;
        s.serialize_field("presets", &p.recipe.presets)?;
        s.end()
    } else {
        serializer.serialize_none()
    }
}
impl CanvasWeatherForecast {
    pub(super) fn validate_binding(
        &self,
        initial: CanvasWeatherState,
        clock: CanvasSolarParameters,
        day: f64,
    ) -> Result<(), &'static str> {
        if self.recipe.initial != initial
            || self.recipe.clock != clock
            || self.recipe.day_length_seconds != day
        {
            return Err("天气预报与权威场景时钟、不变起点不匹配");
        }
        Ok(())
    }
    pub fn new(
        config: CanvasForecastConfig,
        presets: Vec<CanvasForecastPreset>,
        initial: CanvasWeatherState,
        clock: CanvasSolarParameters,
        day_length_seconds: f64,
    ) -> Result<Self, &'static str> {
        Recipe {
            config,
            presets,
            initial,
            clock,
            day_length_seconds,
        }
        .try_into()
    }
    pub(super) fn sample(&self, t: f64) -> Result<ForecastSample, &'static str> {
        self.index.sample(&self.recipe, t)
    }
    pub(super) fn latest_lightning(&self, t: f64) -> Result<Option<u64>, &'static str> {
        self.index.latest_strike(&self.recipe, t)
    }
    /// 返回当前之后的实际时段，解析的是同一播放序列。
    /// 显式跳转可按帧预算生成检查点；返回已覆盖的开区间右端。
    pub fn prepare_until(
        &self,
        seconds: f64,
        max_new_intervals: usize,
    ) -> Result<f64, &'static str> {
        if !seconds.is_finite() || seconds < 0. {
            return Err("预报时刻必须为非负有限秒数");
        }
        self.index.prepare(&self.recipe, seconds, max_new_intervals)
    }
    /// 仅显式顺序轮播返回可点选目录。原随机预报的季节和筛选语义不变。
    pub fn cycle(&self) -> Option<&[CanvasForecastPreset]> {
        self.recipe
            .config
            .cycle_presets
            .then_some(self.recipe.presets.as_slice())
    }
    /// 查询当前段，无需逐帧分配未来窗口。
    pub fn current(&self, seconds: f64) -> Result<CanvasForecastWindow<'_>, &'static str> {
        self.index.window(&self.recipe, seconds)
    }
    pub fn upcoming(&self, seconds: f64) -> Result<Vec<CanvasForecastWindow<'_>>, &'static str> {
        Ok(self.windows_at(seconds)?.1)
    }
    pub(super) fn windows_at(
        &self,
        seconds: f64,
    ) -> Result<(CanvasForecastWindow<'_>, Vec<CanvasForecastWindow<'_>>), &'static str> {
        let current = self.index.window(&self.recipe, seconds)?;
        let mut at = current.ends_at_seconds;
        let next = (0..self.recipe.config.lookahead)
            .map(|_| {
                let next = self.index.window(&self.recipe, at)?;
                at = next.ends_at_seconds;
                Ok(next)
            })
            .collect::<Result<Vec<_>, &'static str>>()?;
        Ok((current, next))
    }
}
impl TryFrom<Recipe> for CanvasWeatherForecast {
    type Error = &'static str;
    fn try_from(recipe: Recipe) -> Result<Self, Self::Error> {
        recipe.config.validate()?;
        recipe.initial.validate()?;
        recipe.clock.validate()?;
        if !(0.0..=31_536_000.).contains(&recipe.day_length_seconds)
            || (recipe.day_length_seconds > 0. && recipe.day_length_seconds < 1.)
        {
            return Err("天气预报的模拟昼长无效");
        }
        if recipe.presets.is_empty() || recipe.presets.len() > u16::MAX as usize {
            return Err("自动天气需要1–65535个候选预设");
        }
        let mut ids = HashSet::new();
        let mut totals = [0.; 4];
        let mut ranks: [HashSet<i32>; 4] = Default::default();
        for p in &recipe.presets {
            p.validate()?;
            if let Some(order) = p.season_ranks {
                for (rank, seen) in order.into_iter().zip(&mut ranks) {
                    if rank >= 0 && !seen.insert(rank) {
                        return Err("同一季天气候选顺序重复");
                    }
                }
            }
            if !ids.insert(&p.id) {
                return Err("天气预设稳定身份重复");
            }
            for (sum, weight) in totals.iter_mut().zip(p.weights) {
                *sum += weight;
            }
        }
        if !recipe.config.cycle_presets
            && totals.iter().any(|sum| !f64::is_finite(*sum) || *sum <= 0.)
        {
            return Err("每个季节都须至少有一个正权重候选天气");
        }
        let index = Arc::new(ForecastIndex::new(&recipe));
        Ok(Self { recipe, index })
    }
}
