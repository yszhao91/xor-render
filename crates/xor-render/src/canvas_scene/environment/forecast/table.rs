//! 逐次随机流、季节概率与分段风速积分。随机状态跟随运行时检查点保存。
use super::{CanvasWeatherState, Recipe};
#[derive(Clone, Debug)]
pub(super) struct Stream(pub u32);
impl Stream {
    /// 32位回绕、最高23位尾数。固定作者种子可跨依赖升级回放。
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(196_314_165).wrapping_add(907_633_515);
        f64::from(self.0 >> 9) / 8_388_608.
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Choice {
    pub target: u16,
    pub duration: f64,
}
pub(super) fn season_at(r: &Recipe, t: f64) -> (usize, usize, f64) {
    let elapsed_days = if r.day_length_seconds > 0. {
        t / r.day_length_seconds
    } else {
        0.
    };
    let (progress, days) = r
        .clock
        .gregorian_year_progress(elapsed_days)
        .expect("天气时钟已验证");
    // 格里高利历冬至偏移按跨年时的日序表示（12月下旬为负）。
    let solstice = -11.;
    let phase = ((progress - solstice
        + 1.
        + if r.config.meteorological_seasons {
            days / 18.
        } else {
            0.
        })
        / (days / 4.)
        + 3.5
        + if r.clock.latitude_degrees > 0. {
            3.
        } else {
            5.
        })
    .rem_euclid(4.);
    let lower = phase.floor() as usize;
    (lower, (lower + 1) % 4, phase.fract())
}
#[derive(Debug)]
pub(super) struct Distribution {
    totals: [f64; 4],
    orders: [Vec<u16>; 16],
}
impl Distribution {
    pub fn new(r: &Recipe) -> Self {
        let totals = std::array::from_fn(|s| r.presets.iter().map(|p| p.weights[s]).sum());
        // 合成表依次插入当前有效季节中的各项。显式零权重保其顺序，缺席的项不插入。
        let orders = std::array::from_fn(|mask| {
            let mut seen = vec![false; r.presets.len()];
            let mut order = Vec::new();
            for season in 0..4 {
                if mask & (1 << season) == 0 {
                    continue;
                }
                let mut indices: Vec<_> = r
                    .presets
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| {
                        let rank = p.season_ranks.map_or(i as i32, |a| a[season]);
                        (rank >= 0).then_some((rank, i))
                    })
                    .collect();
                indices.sort_unstable();
                for (_, i) in indices {
                    if !seen[i] {
                        seen[i] = true;
                        order.push(i as u16);
                    }
                }
            }
            order
        });
        Self { totals, orders }
    }
}
pub(super) fn draw(
    r: &Recipe,
    rng: &mut Stream,
    t: f64,
    distribution: &Distribution,
    previous: Option<CanvasWeatherState>,
) -> Choice {
    let (i, j, a) = season_at(r, t);
    let totals = distribution.totals;
    let mask = (1 << i) | if a > 0. { 1 << j } else { 0 };
    let order = &distribution.orders[mask];
    let weight = |p: &super::CanvasForecastPreset| {
        p.weights[i] / totals[i] * (1. - a) + p.weights[j] / totals[j] * a
    };
    let allowed = |p: &super::CanvasForecastPreset| {
        previous.is_none_or(|prev| {
            (p.state.cloud_coverage - prev.cloud_coverage).abs() <= r.config.max_cloud_change
                && (!r.config.separate_rain_snow
                    || !((p.state.rain > 0. && prev.snow > 0.)
                        || (p.state.snow > 0. && prev.rain > 0.)))
        })
    };
    let filtered: f64 = r.presets.iter().filter(|p| allowed(p)).map(weight).sum();
    // 过滤后若无正概率天气，恢复季节表，保证单预设项目也能正常运行。
    let mut threshold = rng.unit() * if filtered > 0. { filtered } else { 1. };
    let mut target = 0;
    for &idx in order {
        let p = &r.presets[usize::from(idx)];
        let w = weight(p);
        if w <= 0. || (filtered > 0. && !allowed(p)) {
            continue;
        }
        target = idx;
        if threshold < w {
            break;
        }
        threshold -= w;
    }
    let c = &r.config;
    // 决策推进景观随机流一次；时长从其后继副本采样，下一次选型复用这个分数。
    let u = rng.clone().unit() as f32;
    let duration = if c.min_seconds == c.max_seconds {
        c.min_seconds
    } else {
        f64::from(c.min_seconds as f32 + (c.max_seconds - c.min_seconds) as f32 * u)
            .clamp(c.min_seconds.next_up(), c.max_seconds.next_down())
    };
    Choice { target, duration }
}
/// 自动天气以二次EaseInOut过渡；它的解析原函数用于连续移云，避免逐帧数值积分。
pub(super) fn eased(x: f64) -> f64 {
    if x < 0.5 {
        2. * x * x
    } else {
        1. - 2. * (1. - x).powi(2)
    }
}
pub(super) fn wind_integral(start: f32, end: f32, age: f64, fade: f64) -> f64 {
    let linear = age.min(fade);
    let (a, b) = (f64::from(start), f64::from(end));
    let ramp = if fade > 0. {
        let x = linear / fade;
        let area = if x <= 0.5 {
            (2. / 3.) * x * x * x
        } else {
            x - 0.5 + (2. / 3.) * (1. - x).powi(3)
        };
        a * linear + (b - a) * fade * area
    } else {
        0.
    };
    ramp + (age - linear) * b
}
