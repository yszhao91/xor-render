//! 每个发射器只有submitted元数据；固定时间欠账明确重置，不声称完整追赶。
use crate::canvas_scene::CanvasParticleParameters;
pub(super) const STEP: f64 = 1.0 / 60.0;
pub(super) const MAX_STEPS: u32 = 16;
#[derive(Clone, Copy, Default)]
pub(super) struct Clock {
    pub time: f64,
    pub remainder: f64,
    pub emission: f64,
    pub serial: u32,
}
pub(super) struct Advance {
    pub clock: Clock,
    pub steps: u32,
    pub first_serial: u32,
    pub spawn_count: u32,
    pub reset: bool,
    pub overflow: u64,
}
pub(super) fn advance(previous: Option<Clock>, now: f64, p: CanvasParticleParameters) -> Advance {
    let reset =
        previous.is_some_and(|c| now < c.time || now - c.time > STEP * f64::from(MAX_STEPS));
    let mut clock = previous.filter(|_| !reset).unwrap_or(Clock {
        time: now,
        ..Default::default()
    });
    let delta = if reset {
        STEP * f64::from(MAX_STEPS)
    } else {
        previous.map_or(STEP, |_| now - clock.time) + clock.remainder
    };
    let steps = if p.playing {
        (delta / STEP).floor().clamp(0.0, f64::from(MAX_STEPS)) as u32
    } else {
        0
    };
    clock.time = now;
    clock.remainder = if p.playing {
        (delta - f64::from(steps) * STEP).max(0.0)
    } else {
        0.0
    };
    let emitted = if p.playing {
        clock.emission + f64::from(p.emission_rate) * STEP * f64::from(steps)
    } else {
        clock.emission
    };
    let births = emitted.floor() as u64;
    clock.emission = emitted - births as f64;
    let spawn_count = births.min(u64::from(p.capacity)) as u32;
    // 环形容量只保最新birth；明确报告掉队数量，所有GPU访问仍严格<capacity。
    let first_serial = clock
        .serial
        .wrapping_add((births - u64::from(spawn_count)) as u32);
    clock.serial = clock.serial.wrapping_add(births as u32);
    Advance {
        clock,
        steps,
        first_serial,
        spawn_count,
        reset,
        overflow: births - u64::from(spawn_count),
    }
}
pub(super) fn same_recipe(a: CanvasParticleParameters, b: CanvasParticleParameters) -> bool {
    let mut a = a;
    let mut b = b;
    a.playing = true;
    b.playing = true;
    a.emission_rate = 0.0;
    b.emission_rate = 0.0;
    a == b
}
