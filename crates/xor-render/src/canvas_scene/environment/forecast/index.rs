//! 连续随机过程只按已经跨过的天气段推进。顺序播放常数查询；任意已访问时刻二分恢复检查点。
use super::{
    cursor::{Cursor, Event},
    table::Distribution,
    CanvasForecastWindow, ForecastSample, Recipe,
};
use std::sync::RwLock;
const PAGE: usize = 128;
// 以64个在途预报的最坏情形估算，检查点持久内存上限约40 MiB。
// 单次冷调用还受65536个新区间及约一百万次候选遍历的预算约束。
const MAX_EVENTS: u64 = 4_194_304;
const MAX_COLD_EVENTS: usize = 65_536;
const HORIZON: &str = "自动天气超出4194304个天气段的可查询时域";
const COLD: &str = "该时刻超出单次天气跳转预算；可按批预热检查点或选取较近时刻";
#[derive(Debug)]
pub(super) struct ForecastIndex {
    cache: RwLock<Cache>,
    distribution: Distribution,
}
#[derive(Debug)]
struct Cache {
    checkpoints: Vec<Cursor>,
    tail: Cursor,
    live: Vec<Event>,
    replay: Vec<Event>,
}
fn find(page: &[Event], t: f64) -> Option<Event> {
    if let Some(last) = page.last() {
        if last.start <= t && t < last.end {
            return Some(*last);
        }
    }
    if t < page.first()?.start || t >= page.last()?.end {
        return None;
    }
    Some(page[page.partition_point(|e| e.start <= t) - 1])
}
impl Cache {
    fn at(&self, t: f64) -> Option<Event> {
        find(&self.live, t).or_else(|| find(&self.replay, t))
    }
    fn advance(&mut self, r: &Recipe, distribution: &Distribution) {
        self.tail.advance(r, distribution);
        if self.tail.ordinal.is_multiple_of(PAGE as u64) {
            self.checkpoints.push(self.tail.clone());
            self.live.clear();
        }
        self.live.push(self.tail.event);
    }
}
impl ForecastIndex {
    pub fn new(r: &Recipe) -> Self {
        let distribution = Distribution::new(r);
        let tail = Cursor::new(r, &distribution);
        let live = Vec::from([tail.event]);
        Self {
            distribution,
            cache: RwLock::new(Cache {
                checkpoints: vec![tail.clone()],
                tail,
                live,
                replay: Vec::new(),
            }),
        }
    }
    fn event(&self, r: &Recipe, t: f64) -> Result<Event, &'static str> {
        if !t.is_finite() || t < 0. {
            return Err("天气时间必须为有限非负秒数");
        }
        if t >= r.config.max_seconds * MAX_EVENTS as f64 {
            return Err(HORIZON);
        }
        if let Some(found) = self.cache.read().unwrap_or_else(|e| e.into_inner()).at(t) {
            return Ok(found);
        }
        let mut cache = self.cache.write().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = cache.at(t) {
            return Ok(found);
        }
        if t >= cache.tail.event.end {
            let budget = MAX_COLD_EVENTS.min((1_048_576 / r.presets.len()).max(1));
            if t >= cache.tail.event.end + budget as f64 * r.config.max_seconds {
                return Err(COLD);
            }
            for _ in 0..budget {
                if cache.tail.ordinal + 1 >= MAX_EVENTS {
                    return Err(HORIZON);
                }
                cache.advance(r, &self.distribution);
                if t < cache.tail.event.end {
                    return Ok(cache.tail.event);
                }
            }
            return Err(COLD);
        }
        let n = cache.checkpoints.partition_point(|c| c.event.start <= t) - 1;
        let mut cursor = cache.checkpoints[n].clone();
        cache.replay.clear();
        for i in 0..PAGE {
            cache.replay.push(cursor.event);
            if i + 1 < PAGE {
                cursor.advance(r, &self.distribution);
            }
        }
        find(&cache.replay, t).ok_or("天气检查点与在途预报不一致")
    }
    /// 冷跳可分批准备，每次最多生成指定数量的新天气段。返回已覆盖的结束时刻。
    pub fn prepare(&self, r: &Recipe, t: f64, budget: usize) -> Result<f64, &'static str> {
        if t >= r.config.max_seconds * MAX_EVENTS as f64 {
            return Err(HORIZON);
        }
        let mut cache = self.cache.write().unwrap_or_else(|e| e.into_inner());
        for _ in 0..budget
            .min(MAX_COLD_EVENTS)
            .min((1_048_576 / r.presets.len()).max(1))
        {
            if t < cache.tail.event.end {
                break;
            }
            if cache.tail.ordinal + 1 >= MAX_EVENTS {
                return Err(HORIZON);
            }
            cache.advance(r, &self.distribution);
        }
        Ok(cache.tail.event.end)
    }
    pub fn sample(&self, r: &Recipe, t: f64) -> Result<ForecastSample, &'static str> {
        let e = self.event(r, t)?;
        let (from, to) = e.endpoints(r);
        let fade = e.fade(r);
        let alpha = if fade == 0. {
            1.
        } else {
            ((t - e.start) / fade).clamp(0., 1.) as f32
        };
        Ok(ForecastSample {
            state: from.mix(to, super::table::eased(f64::from(alpha)) as f32),
            integrated_wind: e.wind_to(r, t),
        })
    }
    pub fn latest_strike(&self, r: &Recipe, t: f64) -> Result<Option<u64>, &'static str> {
        Ok(self.event(r, t)?.strike(r, t))
    }
    pub fn window<'a>(
        &self,
        r: &'a Recipe,
        t: f64,
    ) -> Result<CanvasForecastWindow<'a>, &'static str> {
        let e = self.event(r, t)?;
        Ok(CanvasForecastWindow {
            starts_at_seconds: e.start,
            ends_at_seconds: e.end,
            target: e.to.map(|i| r.presets[usize::from(i)].id.as_str()),
        })
    }
}
