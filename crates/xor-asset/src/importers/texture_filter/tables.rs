//! 固定 LUT 来自标准分段函数；逆编码阈值定义在(k+.5)/255处。
mod decode;
mod thresholds;
pub(super) fn decode(value: u8) -> f64 {
    decode::VALUES[value as usize]
}
pub(super) fn encode(value: f64) -> u8 {
    let value = value.clamp(0.0, 1.0);
    thresholds::VALUES.partition_point(|threshold| value >= *threshold) as u8
}
