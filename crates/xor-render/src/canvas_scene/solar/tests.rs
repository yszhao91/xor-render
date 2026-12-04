//! 一项合同覆盖公开几何、UTC等价、闰日、极区、北向与严格旧默认边界。
use super::*;
#[test]
fn e99_solar_direction_uses_real_calendar_utc_and_world_north_without_another_clock() {
    let p = CanvasSolarParameters::default();
    let noon = evaluate_solar_direction(p).unwrap();
    assert!(noon.above_horizon && (78.0..84.0).contains(&noon.elevation_degrees));
    let utc = evaluate_solar_direction(CanvasSolarParameters {
        local_hour: 4.0,
        utc_offset_hours: 0.0,
        ..p
    })
    .unwrap();
    assert_eq!(noon, utc);
    let midnight = evaluate_solar_direction(CanvasSolarParameters {
        local_hour: 0.0,
        ..p
    })
    .unwrap();
    assert!(!midnight.above_horizon && midnight.elevation_degrees < -30.0);
    let rotation = evaluate_solar_direction(CanvasSolarParameters {
        north_rotation_degrees: 90.0,
        ..p
    })
    .unwrap();
    assert_eq!(rotation.elevation_degrees, noon.elevation_degrees);
    assert!((rotation.ray_direction[0] + noon.ray_direction[2]).abs() < 1e-6);
    assert!((rotation.ray_direction[2] - noon.ray_direction[0]).abs() < 1e-6);
    for latitude in [-90.0, -66.5, 0.0, 66.5, 90.0] {
        let a = evaluate_solar_direction(CanvasSolarParameters {
            latitude_degrees: latitude,
            ..p
        })
        .unwrap();
        assert!(a.ray_direction.iter().all(|v| v.is_finite()));
        assert!((a.ray_direction.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-6);
        assert!((0.0..360.0).contains(&a.azimuth_degrees));
    }
    assert!(evaluate_solar_direction(CanvasSolarParameters {
        year: 2024,
        month: 2,
        day: 29,
        ..p
    })
    .is_ok());
    for bad in [
        CanvasSolarParameters {
            year: 2025,
            month: 2,
            day: 29,
            ..p
        },
        CanvasSolarParameters {
            local_hour: 24.0,
            ..p
        },
        CanvasSolarParameters {
            latitude_degrees: 91.0,
            ..p
        },
        CanvasSolarParameters {
            longitude_degrees: f64::NAN,
            ..p
        },
        CanvasSolarParameters {
            utc_offset_hours: 15.0,
            ..p
        },
    ] {
        assert!(evaluate_solar_direction(bad).is_err());
    }
    let west = CanvasSolarParameters {
        year: 2026,
        month: 1,
        day: 1,
        local_hour: 1.0,
        utc_offset_hours: 8.0,
        ..p
    };
    let previous_utc = CanvasSolarParameters {
        year: 2025,
        month: 12,
        day: 31,
        local_hour: 17.0,
        utc_offset_hours: 0.0,
        ..p
    };
    assert_eq!(
        evaluate_solar_direction(west).unwrap(),
        evaluate_solar_direction(previous_utc).unwrap()
    );
}
