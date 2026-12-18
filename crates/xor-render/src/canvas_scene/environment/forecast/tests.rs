use super::*;
#[test]
fn seasons_keep_gregorian_centuries_after_the_ephemeris_ends() {
    let clock = CanvasSolarParameters {
        year: 2000,
        month: 1,
        day: 1,
        local_hour: 18.,
        ..Default::default()
    };
    // 从2000-01-01到2100年有36525日，至2400年为一个146097日的完整周期。
    // 2100-02-28之后是三月一日，2400-02-28之后有闰日；首日以零计。
    for (days, expected) in [
        (36_524.5, (0.25, 365.)),
        (36_525. + 58., (58.75, 365.)),
        (36_525. + 58.5, (59.25, 365.)),
        (146_096.5, (0.25, 366.)),
        (146_097. + 58.5, (59.25, 366.)),
        (146_097. + 59.5, (60.25, 366.)),
    ] {
        assert_eq!(clock.gregorian_year_progress(days), Ok(expected));
    }
    let end = clock.after_solar_days(146_097.).unwrap();
    assert_eq!((end.year, end.month, end.day), (2099, 12, 31));

    let mut recipe = forecast(3).recipe;
    recipe.clock = clock;
    recipe.day_length_seconds = 1200.;
    let season = |days| table::season_at(&recipe, days * recipe.day_length_seconds);
    assert_eq!(season(146_097. + 58.5), season(58.5));
    assert_ne!(season(36_525.), season(36_525. + 180.));
}
fn forecast(seed: u32) -> CanvasWeatherForecast {
    let p = |id: &str, wind: f32, rain: f32, lightning: f32| CanvasForecastPreset {
        id: id.into(),
        weights: [1.; 4],
        season_ranks: None,
        state: CanvasWeatherState {
            wind,
            rain,
            lightning,
            ..CanvasWeatherState::CLEAR
        },
    };
    CanvasWeatherForecast::new(
        CanvasForecastConfig {
            cycle_presets: false,
            seed,
            lookahead: 8,
            min_seconds: 20.,
            max_seconds: 40.,
            transition_fraction: 0.35,
            max_cloud_change: 1.,
            separate_rain_snow: false,
            meteorological_seasons: true,
        },
        vec![p("dry", 0.1, 0., 0.), p("storm", 0.95, 0.8, 1.)],
        CanvasWeatherState::CLEAR,
        CanvasSolarParameters::default(),
        0.,
    )
    .unwrap()
}
#[test]
fn persisted_forecast_replays_contiguous_real_windows_and_initial_weather() {
    let f = forecast(12345);
    let serialized = serde_json::to_string(&f).unwrap();
    let restored: CanvasWeatherForecast = serde_json::from_str(&serialized).unwrap();
    let other = forecast(12346);
    assert_eq!(f.sample(0.).unwrap().state, CanvasWeatherState::CLEAR);
    let first = f.upcoming(0.).unwrap();
    assert_eq!(first.len(), 8);
    assert_eq!(first, restored.upcoming(0.).unwrap());
    assert_ne!(first, other.upcoming(0.).unwrap());
    for pair in first.windows(2) {
        assert_eq!(pair[0].ends_at_seconds, pair[1].starts_at_seconds);
    }
    for w in first {
        let duration = w.ends_at_seconds - w.starts_at_seconds;
        assert!((20.0..=40.).contains(&duration));
        let target = f
            .recipe
            .presets
            .iter()
            .find(|p| Some(p.id.as_str()) == w.target)
            .unwrap();
        assert_eq!(
            f.sample(w.starts_at_seconds + 0.9 * duration)
                .unwrap()
                .state,
            target.state
        );
    }
    let mut baseline = f.upcoming(0.).unwrap();
    for _ in 0..10 {
        baseline = f
            .upcoming(baseline.last().unwrap().ends_at_seconds)
            .unwrap();
        if f.upcoming(0.).unwrap()[0].target != baseline[0].target {
            return;
        }
    }
    panic!("预报窗口重复首段，缺乏连续的后续抽选");
}
#[test]
fn wind_is_the_integral_of_the_published_weather_even_across_epoch_boundaries() {
    let f = forecast(9);
    // 独立参照：对称EaseInOut完整过渡的均值为两个端点均值；另用局部导数核对过渡内部。
    let (mut t, mut total) = (0., 0.);
    for _ in 0..2600 {
        let current = f.index.window(&f.recipe, t).unwrap();
        let end = current.ends_at_seconds;
        let width = end - t;
        let fade = width * f.recipe.config.transition_fraction;
        let a = f.sample(t).unwrap().state.wind as f64;
        let b = f.sample(t + 0.8 * width).unwrap().state.wind as f64;
        total += 0.5 * (a + b) * fade + b * (width - fade);
        let got = f.sample(end).unwrap().integrated_wind;
        assert!((total - got).abs() < 2e-5, "at {end}: {total} vs {got}");
        t = end;
    }
    let t = 400_000.;
    let dt = 0.01;
    let a = f.sample(t).unwrap();
    let b = f.sample(t + dt).unwrap();
    assert!(
        ((b.integrated_wind - a.integrated_wind) / dt
            - f64::from(a.state.wind + b.state.wind) * 0.5)
            .abs()
            < 1e-4
    );
}
#[test]
fn thunder_identity_survives_pause_dry_periods_seek_and_double_flash() {
    let f = forecast(3);
    let mut known = None;
    for tick in 0..8000 {
        let t = tick as f64 * 0.5;
        let start = 0.;
        if t >= 4. {
            let center = start + 4. + 12. * ((t - 4.) / 12.).floor();
            if f.sample(center).unwrap().state.lightning > 0. {
                known = Some(((center - 4.) / 12.).round() as u64);
            }
        }
        assert_eq!(f.latest_lightning(t).unwrap(), known);
        if let Some(id) = known {
            assert_eq!(
                f.latest_lightning(4. + 12. * id as f64 + 0.27).unwrap(),
                Some(id)
            );
        }
    }
    let a = f.latest_lightning(100_000.).unwrap();
    assert!(a.is_some());
    assert_eq!(a, f.latest_lightning(100_000.).unwrap());
    assert_eq!(None, f.latest_lightning(0.).unwrap());
}
#[test]
fn zero_weight_presets_stay_out_of_regional_season_and_invalid_recipes_fail() {
    let mut r = forecast(1).recipe;
    r.presets[0].weights = [0.; 4];
    let only: CanvasWeatherForecast = r.clone().try_into().unwrap();
    assert!(
        only.upcoming(0.)
            .unwrap()
            .iter()
            .all(|w| w.target == Some("storm"))
    );
    r.presets[1].weights[3] = 0.;
    assert!(CanvasWeatherForecast::try_from(r).is_err());
}

#[test]
fn cold_seek_is_bounded_and_cooperative_preparation_resumes_the_same_sequence() {
    let f = forecast(123);
    assert!(f.sample(f64::from(f32::MAX)).is_err());
    assert!(f.latest_lightning(f64::INFINITY).is_err());
    assert!(f.upcoming(f64::NAN).is_err());
    assert!(f.prepare_until(1e30, usize::MAX).is_err());
    assert!(f.upcoming(5_000_000.).is_err());
    let first = f.prepare_until(5_000_000., 8).unwrap();
    let unchanged = f.prepare_until(5_000_000., 0).unwrap();
    assert_eq!(first, unchanged);
    assert!(first <= 9. * 40.);
    let mut end = first;
    while end <= 300000. {
        end = f.prepare_until(300000., 128).unwrap();
    }
    let from_steps = f.sample(300000.).unwrap();
    let direct = forecast(123).sample(300000.).unwrap();
    assert_eq!(from_steps.state, direct.state);
    assert_eq!(from_steps.integrated_wind, direct.integrated_wind);
}
#[test]
fn weighted_selection_retains_season_order_and_source_transition_filters() {
    let mut recipe = forecast(5).recipe;
    recipe.config.max_cloud_change = 0.6;
    recipe.config.separate_rain_snow = true;
    let baseline = recipe.presets[0].clone();
    recipe.presets = [
        ("dry", 0.2, 0., 0.),
        ("rain", 0.65, 1., 0.),
        ("snow", 0.65, 0., 1.),
        ("overcast", 0.95, 0., 0.),
    ]
    .into_iter()
    .map(|(id, cloud_coverage, rain, snow)| CanvasForecastPreset {
        id: id.into(),
        state: CanvasWeatherState {
            cloud_coverage,
            rain,
            snow,
            ..CanvasWeatherState::CLEAR
        },
        ..baseline.clone()
    })
    .collect();
    for (i, p) in recipe.presets.iter_mut().enumerate() {
        p.season_ranks = Some([3 - i as i32; 4])
    }
    let reference: CanvasWeatherForecast = recipe.clone().try_into().unwrap();
    recipe.presets.reverse();
    let reordered: CanvasWeatherForecast = recipe.clone().try_into().unwrap();
    assert_eq!(
        reference.upcoming(0.).unwrap(),
        reordered.upcoming(0.).unwrap()
    );
    let distribution = super::table::Distribution::new(&recipe);
    let mut stream = super::table::Stream(33);
    for _ in 0..1000 {
        let rain = recipe
            .presets
            .iter()
            .find(|x| x.id == "rain")
            .unwrap()
            .state;
        let next = super::table::draw(&recipe, &mut stream, 0., &distribution, Some(rain));
        assert_eq!(recipe.presets[usize::from(next.target)].state.snow, 0.);
        let clear = CanvasWeatherState::CLEAR;
        let next = super::table::draw(&recipe, &mut stream, 0., &distribution, Some(clear));
        assert_eq!(recipe.presets[usize::from(next.target)].id, "dry");
    }
}
#[test]
fn quadratic_ease_and_partial_wind_integral_match_independent_quadrature() {
    use super::table::{eased, wind_integral};
    assert_eq!(eased(0.25), 0.125);
    assert_eq!(eased(0.75), 0.875);
    for end in [0.1, 0.5, 0.85, 1., 4.] {
        let n = 4000;
        let integral = (0..n)
            .map(|i| {
                let u = (f64::from(i) + 0.5) * end / f64::from(n);
                0.25 + 0.5 * eased(u.min(1.))
            })
            .sum::<f64>()
            * end
            / f64::from(n);
        assert!((integral - wind_integral(0.25, 0.75, end, 1.)).abs() < 1e-6);
    }
}

#[test]
fn ordered_weather_visits_zero_weight_presets_and_rewinds_with_wind_and_thunder() {
    let mut r = forecast(18).recipe;
    r.config.cycle_presets = true;
    r.config.min_seconds = 6.;
    r.config.transition_fraction = 0.25;
    for preset in &mut r.presets {
        preset.weights = [0.; 4];
    }
    let f = CanvasWeatherForecast::try_from(r).unwrap();
    let same: CanvasWeatherForecast =
        serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
    for n in [0, 1, 2, 130, 513, 3, 2, 1] {
        let t = (n * 6) as f64;
        let p = &f.cycle().unwrap()[n % 2];
        assert_eq!(f.current(t).unwrap().target, Some(p.id.as_str()));
        assert_eq!(f.sample(t + 2.).unwrap().state, p.state);
        assert_eq!(same.sample(t + 2.).unwrap().state, p.state);
        assert_eq!(f.upcoming(t).unwrap()[0], f.current(t + 6.).unwrap());
    }
    assert_eq!(f.sample(6.).unwrap().state, f.cycle().unwrap()[0].state);
    assert_eq!(f.latest_lightning(5.).unwrap(), None);
    assert!(f.sample(12.).unwrap().integrated_wind > f.sample(6.).unwrap().integrated_wind);
}
