//! NOAA fractional-year短式，统一UTC日历后按当地真太阳时解析东/北/天顶分量。
use super::{
    types::{leap, month_days},
    CanvasSolarParameters, CanvasSolarPosition,
};
/// 原作者一次更新时求值；无大气、折射、地形地平线或光度自动推断。
pub fn evaluate_solar_direction(
    p: CanvasSolarParameters,
) -> Result<CanvasSolarPosition, &'static str> {
    p.validate()?;
    let ordinal = (1..p.month)
        .map(|month| i32::from(month_days(p.year, month)))
        .sum::<i32>()
        + i32::from(p.day);
    let (mut year, mut day) = (p.year, ordinal);
    let utc_hour = p.local_hour - p.utc_offset_hours;
    day += (utc_hour / 24.0).floor() as i32;
    if day < 1 {
        year -= 1;
        day += year_days(year);
    }
    if day > year_days(year) {
        day -= year_days(year);
        year += 1;
    }
    let gamma = std::f64::consts::TAU / f64::from(year_days(year))
        * (f64::from(day - 1) + (utc_hour.rem_euclid(24.0) - 12.0) / 24.0);
    let equation = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let declination = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let solar_minutes = (p.local_hour * 60.0 + equation + 4.0 * p.longitude_degrees
        - 60.0 * p.utc_offset_hours)
        .rem_euclid(1440.0);
    let hour_angle = (solar_minutes / 4.0 - 180.0).to_radians();
    let latitude = p.latitude_degrees.to_radians();
    let east = -declination.cos() * hour_angle.sin();
    let up =
        latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * hour_angle.cos();
    let north =
        latitude.cos() * declination.sin() - latitude.sin() * declination.cos() * hour_angle.cos();
    Ok(CanvasSolarPosition {
        ray_direction: observer_direction(east, up, north, p.north_rotation_degrees).map(|v| -v),
        elevation_degrees: up.clamp(-1.0, 1.0).asin().to_degrees(),
        azimuth_degrees: east.atan2(north).to_degrees().rem_euclid(360.0),
        above_horizon: up > 0.0,
    })
}
/// 地平坐标转同一Xor世界方向。天文太阳和地表观测月球共用北向轴和归一化。
pub(super) fn observer_direction(
    east: f64,
    up: f64,
    north: f64,
    north_rotation_degrees: f64,
) -> [f32; 3] {
    let (s, c) = north_rotation_degrees
        .rem_euclid(360.)
        .to_radians()
        .sin_cos();
    let v = [east * c + north * s, up, east * s - north * c];
    let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| (x / norm) as f32)
}
fn year_days(year: u16) -> i32 {
    if leap(year) {
        366
    } else {
        365
    }
}
