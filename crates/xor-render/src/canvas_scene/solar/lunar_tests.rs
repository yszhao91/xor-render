//! 用US Naval Observatory公开的天球方位/月相核查地表观测，不以太阳反向代替月球。
use super::*;
#[test]
fn civil_sky_clock_crosses_leap_day_year_and_utc_without_wrapping_back() {
    let mut p = CanvasSolarParameters {
        year: 2024,
        month: 2,
        day: 28,
        local_hour: 18.,
        utc_offset_hours: 8.,
        ..Default::default()
    };
    let leap = p.after_solar_days(0.5).unwrap();
    assert_eq!(
        (leap.year, leap.month, leap.day, leap.local_hour),
        (2024, 2, 29, 6.)
    );
    let march = p.after_solar_days(1.5).unwrap();
    assert_eq!((march.month, march.day, march.local_hour), (3, 1, 6.));
    p.month = 12;
    p.day = 31;
    let next = p.after_solar_days(1.).unwrap();
    assert_eq!(
        (next.year, next.month, next.day, next.local_hour),
        (2025, 1, 1, 18.)
    );
    p.year = 2099;
    let last = p.after_solar_days(1.).unwrap();
    assert_eq!((last.year, last.month, last.day), (2099, 12, 31));
    assert!(last.local_hour > 23.9999 && last.local_hour < 24.);
    assert!(p.after_solar_days(f64::NAN).is_err());
}
#[test]
fn lunar_topocentric_direction_and_phase_match_usno_eclipse_and_observer_tables() {
    // USNO Patemon Gunungpati (2026),三组不同时相。高度大于40°，折射差<0.03°。
    let patemon = CanvasSolarParameters {
        year: 2026,
        latitude_degrees: -7.0667,
        longitude_degrees: 110.4024,
        utc_offset_hours: 7.,
        ..Default::default()
    };
    let texas = CanvasSolarParameters {
        year: 2024,
        month: 4,
        day: 8,
        local_hour: 18. + 43. / 60. + 12.5 / 3600.,
        latitude_degrees: 32.976292,
        longitude_degrees: -96.582335,
        utc_offset_hours: 0.,
        ..Default::default()
    };
    for (p, alt, az, fraction) in [
        (
            CanvasSolarParameters {
                month: 2,
                day: 24,
                local_hour: 15.,
                ..patemon
            },
            41.5_f64,
            44.9_f64,
            0.48_f32,
        ),
        (
            CanvasSolarParameters {
                month: 4,
                day: 15,
                local_hour: 9.,
                ..patemon
            },
            79.,
            60.,
            0.08,
        ),
        (
            CanvasSolarParameters {
                month: 5,
                day: 29,
                local_hour: 4. / 60.,
                ..patemon
            },
            50.4,
            249.3,
            0.94,
        ),
        // USNO 美得州实测站点日全食最大时，日月在表列方位重合，月面照明趋近0。
        (texas, 64.4, 188.8, 0.),
    ] {
        let moon = evaluate_lunar_direction(p).unwrap();
        let az = az.to_radians();
        let alt = alt.to_radians();
        let expected = [az.sin() * alt.cos(), alt.sin(), -az.cos() * alt.cos()];
        let dot = moon
            .direction_world
            .into_iter()
            .zip(expected)
            .map(|(a, b)| f64::from(a) * b)
            .sum::<f64>();
        let error = dot.clamp(-1., 1.).acos().to_degrees();
        assert!(error < 0.25, "{p:?}: 角距离误差 {error}°");
        assert!(
            (moon.illuminated_fraction - fraction).abs() < 0.015,
            "{p:?}: {moon:?}"
        );
    }
}
