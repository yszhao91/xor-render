//! Meeus月球黄道级数主周期项（Astronomical Algorithms 第47章、ERFA moon98）。
//! UT近似动力时、忽略章动及折射；目标为天空画面，不用于精密星历。
use super::CanvasSolarParameters;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasLunarPosition {
    /// 观察者指向月球，已扣除地面观测视差，沿用场景北向。
    pub direction_world: [f32; 3],
    /// 地心可见月面受光比例。
    pub illuminated_fraction: f32,
}
/// 根据已有日期、地理位置计算独立于主光的月球方向和月相。
pub fn evaluate_lunar_direction(
    p: CanvasSolarParameters,
) -> Result<CanvasLunarPosition, &'static str> {
    p.validate()?;
    let day = p.j2000_days();
    let t = day / 36_525.;
    let rad = |degrees: f64| degrees.rem_euclid(360.).to_radians();
    let l = rad(218.3164477 + 481267.88123421 * t - 0.0015786 * t * t);
    let d = rad(297.8501921 + 445267.1114034 * t - 0.0018819 * t * t);
    let m = rad(357.5291092 + 35999.0502909 * t - 0.0001536 * t * t);
    let mp = rad(134.9633964 + 477198.8675055 * t + 0.0087414 * t * t);
    let f = rad(93.2720950 + 483202.0175233 * t - 0.0036539 * t * t);
    let e = 1. - 0.002516 * t - 0.0000074 * t * t;
    let lon = l
        + (6.288774 * mp.sin()
            + 1.274027 * (2. * d - mp).sin()
            + 0.658314 * (2. * d).sin()
            + 0.213618 * (2. * mp).sin()
            - 0.185116 * e * m.sin()
            - 0.114332 * (2. * f).sin()
            + 0.058793 * (2. * d - 2. * mp).sin()
            + 0.057066 * e * (2. * d - m - mp).sin()
            + 0.053322 * (2. * d + mp).sin()
            + 0.045758 * e * (2. * d - m).sin()
            - 0.040923 * e * (m - mp).sin()
            - 0.034720 * d.sin()
            - 0.030383 * e * (m + mp).sin())
        .to_radians();
    let lat = (5.128122 * f.sin()
        + 0.280602 * (mp + f).sin()
        + 0.277693 * (mp - f).sin()
        + 0.173237 * (2. * d - f).sin()
        + 0.055413 * (2. * d - mp + f).sin()
        + 0.046271 * (2. * d - mp - f).sin()
        + 0.032573 * (2. * d + f).sin()
        + 0.017198 * (2. * mp + f).sin()
        + 0.009266 * (2. * d + mp - f).sin()
        + 0.008822 * (2. * mp - f).sin())
    .to_radians();
    let distance_km = 385000.56
        - 20905.355 * mp.cos()
        - 3699.111 * (2. * d - mp).cos()
        - 2955.968 * (2. * d).cos()
        - 569.925 * (2. * mp).cos()
        + 48.888 * e * m.cos()
        - 3.149 * (2. * f).cos();
    let (sl, cl) = lon.sin_cos();
    let (sb, cb) = lat.sin_cos();
    let (se, ce) = rad(23.439291 - 0.0130042 * t).sin_cos();
    let (x, y, z) = (cb * cl, cb * sl * ce - sb * se, cb * sl * se + sb * ce);
    let (st, ct) =
        rad(280.46061837 + 360.98564736629 * day + 0.000387933 * t * t + p.longitude_degrees)
            .sin_cos();
    let (sp, cp) = p.latitude_degrees.to_radians().sin_cos();
    // WGS84观测者海平面；世界高度超出山脉尺度时应另行引入观测海拔。
    let e2 = 0.00669437999014;
    let n = 6378.137 / (1. - e2 * sp * sp).sqrt();
    let radial = (ct * x + st * y) * distance_km - n * cp;
    let vertical = z * distance_km - n * (1. - e2) * sp;
    let east = (-st * x + ct * y) * distance_km;
    let up = cp * radial + sp * vertical;
    let north = -sp * radial + cp * vertical;
    let direction =
        super::calculation::observer_direction(east, up, north, p.north_rotation_degrees);
    // 从月球看太阳/地球的夹角；保留日月距离比例，四分月附近也适用。
    let sun_lon = rad(280.46646 + 36000.76983 * t + 1.914602 * m.sin() + 0.019993 * (2. * m).sin());
    let elongation_cos = (cb * (lon - sun_lon).cos()).clamp(-1., 1.);
    let ratio =
        distance_km / (149_597_870.7 * (1.00014 - 0.01671 * m.cos() - 0.00014 * (2. * m).cos()));
    let phase_cos =
        (ratio - elongation_cos) / (1. + ratio * ratio - 2. * ratio * elongation_cos).sqrt();
    Ok(CanvasLunarPosition {
        direction_world: direction,
        illuminated_fraction: ((1. + phase_cos) * 0.5).clamp(0., 1.) as f32,
    })
}
