//! 每128段保存一次可恢复的随机状态、在途预报、风积分与最近雷击。时间单位为模拟秒。
use super::{
    CanvasWeatherState, Recipe,
    table::{Choice, Distribution, Stream, draw, wind_integral},
};
use std::collections::VecDeque;
#[derive(Clone, Copy, Debug)]
pub(super) struct Event {
    pub start: f64,
    pub end: f64,
    pub from: Option<u16>,
    pub to: Option<u16>,
    pub wind_before: f64,
    pub preceding_strike: Option<u64>,
}
impl Event {
    fn state(r: &Recipe, id: Option<u16>) -> CanvasWeatherState {
        id.map_or(r.initial, |i| r.presets[usize::from(i)].state)
    }
    pub fn endpoints(&self, r: &Recipe) -> (CanvasWeatherState, CanvasWeatherState) {
        (Self::state(r, self.from), Self::state(r, self.to))
    }
    pub fn fade(&self, r: &Recipe) -> f64 {
        (self.end - self.start) * r.config.transition_fraction
    }
    pub fn strike(&self, r: &Recipe, t: f64) -> Option<u64> {
        let (a, b) = self.endpoints(r);
        let mut last = ((t.min(self.end.next_down()) - 4.) / 12.).floor();
        if b.lightning == 0. {
            if a.lightning == 0. || self.fade(r) == 0. {
                return self.preceding_strike;
            }
            last = last.min(((self.start + self.fade(r) - 4.) / 12.).ceil() - 1.);
        }
        if last < 0. {
            return self.preceding_strike;
        }
        let at = 4. + 12. * last;
        if at < self.start || (at == self.start && a.lightning == 0. && self.fade(r) > 0.) {
            self.preceding_strike
        } else {
            Some(last as u64)
        }
    }
    pub fn wind_to(&self, r: &Recipe, t: f64) -> f64 {
        let (a, b) = self.endpoints(r);
        self.wind_before + wind_integral(a.wind, b.wind, (t - self.start).max(0.), self.fade(r))
    }
}
#[derive(Clone, Debug)]
pub(super) struct Cursor {
    pub event: Event,
    pub ordinal: u64,
    rng: Stream,
    pending: VecDeque<Choice>,
}
impl Cursor {
    pub fn new(r: &Recipe, distribution: &Distribution) -> Self {
        let mut rng = Stream(r.config.seed);
        let mut pending = VecDeque::with_capacity(usize::from(r.config.lookahead));
        if r.config.cycle_presets {
            return Self {
                rng,
                pending,
                ordinal: 0,
                event: Event {
                    start: 0.,
                    end: r.config.min_seconds,
                    from: Some(0),
                    to: Some(0),
                    wind_before: 0.,
                    preceding_strike: None,
                },
            };
        }
        let mut previous = None;
        for _ in 0..r.config.lookahead {
            let next = draw(r, &mut rng, 0., distribution, previous);
            previous = Some(r.presets[usize::from(next.target)].state);
            pending.push_back(next);
        }
        // 起始使用作者指定天气；预先填满队列后另一次抽取只贡献首段的持续时间。
        let initial = draw(r, &mut rng, 0., distribution, Some(r.initial));
        Self {
            rng,
            pending,
            ordinal: 0,
            event: Event {
                start: 0.,
                end: initial.duration,
                from: None,
                to: None,
                wind_before: 0.,
                preceding_strike: None,
            },
        }
    }
    pub fn advance(&mut self, r: &Recipe, distribution: &Distribution) {
        let old = self.event;
        let next = if r.config.cycle_presets {
            // 跳过随机队列，仍共用过渡、风速积分、雷声和跳转检查点。
            Choice {
                target: ((self.ordinal + 1) % r.presets.len() as u64) as u16,
                duration: r.config.min_seconds,
            }
        } else {
            let next = self.pending.pop_front().expect("预报窗口至少为一段");
            let target = r.presets[usize::from(next.target)].state;
            self.pending
                .push_back(draw(r, &mut self.rng, old.end, distribution, Some(target)));
            next
        };
        self.ordinal += 1;
        self.event = Event {
            start: old.end,
            end: old.end + next.duration,
            from: old.to,
            to: Some(next.target),
            wind_before: old.wind_to(r, old.end),
            preceding_strike: old.strike(r, old.end),
        };
    }
}
