//! 正式场景背景 HDR16 回读：日月方向、昼夜亮度、世界云移动，CAD共帧隔离。
use super::*;
use crate::canvas_scene::CanvasAtmosphere;

#[test]
#[ignore = "真实GPU：大气、日月盘、世界云的时钟/摄像机一致性与多视图隔离"]
fn authored_atmosphere_clouds_follow_time_and_world_wind() {
    let context = super::super::data_layers::fixture::context(true);
    let assets = fixture::assets(1);
    let direction = [
        0.0,
        std::f32::consts::FRAC_1_SQRT_2,
        -std::f32::consts::FRAC_1_SQRT_2,
    ];
    let opposite = direction.map(|v| -v);
    let mut atmosphere = CanvasAtmosphere {
        sun_direction_world: direction,
        moon_direction_world: opposite,
        moon_illuminated_fraction: 1.0,
        cloud_coverage: 0.,
        cloud_density: 1.,
        wind_xz_mps: [12., -6.],
        cloud_base_height_m: 1100.,
        cloud_thickness_m: 800.,
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.atmosphere = Some(atmosphere);
    let mut r = fixture::renderer(&context, &scene, &assets);
    let mut requests = fixture::views();
    for (i, v) in requests[..2].iter_mut().enumerate() {
        v.view_camera.as_mut().unwrap().camera = fixture::camera(direction, i == 1);
    }
    let noon = fixture::draw(&mut r, &context, &requests, "weather-clear-noon");
    let sun = reference::pixel(&noon.hdr, 24, 16);
    atmosphere.dust = 1.0;
    scene.environment.atmosphere = Some(atmosphere);
    r.set_scene(&scene);
    let dust = fixture::draw(&mut r, &context, &requests, "weather-sand-day");
    let dusty_sun = reference::pixel(&dust.hdr, 24, 16);
    assert!(
        dusty_sun[2] < sun[2] && dusty_sun[0] / dusty_sun[2] > sun[0] / sun[2],
        "沙尘的入射光消光与色偏不正确"
    );
    atmosphere.dust = 0.0;
    scene.environment.atmosphere = Some(atmosphere);
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(assets.environments[0].asset_key().clone());
    r.set_scene(&scene);
    let ibl = fixture::draw(&mut r, &context, &requests, "weather-sky-with-hdr-ibl");
    assert_eq!(noon.hdr, ibl.hdr, "配置IBL资产仍应使用作者动态天空");
    scene.environment.mode = EnvironmentMode::Preview;
    scene.environment.asset_key = None;
    atmosphere.sun_direction_world = opposite;
    atmosphere.moon_direction_world = direction;
    scene.environment.atmosphere = Some(atmosphere);
    r.set_scene(&scene);
    let night = fixture::draw(&mut r, &context, &requests, "weather-clear-midnight");
    let moon = reference::pixel(&night.hdr, 24, 16);
    assert!(
        sun[0] > 10.0 * moon[0] && moon[0] > 0.0,
        "白昼太阳和夜间满月亮度失序 {sun:?}/{moon:?}"
    );
    atmosphere.moon_illuminated_fraction = 0.0;
    scene.environment.atmosphere = Some(atmosphere);
    r.set_scene(&scene);
    let new_moon = fixture::draw(&mut r, &context, &requests, "weather-new-moon");
    assert!(
        moon[0] > 20.0 * reference::pixel(&new_moon.hdr, 24, 16)[0],
        "相同月盘方向的新月应主要显示微弱地照"
    );
    atmosphere.moon_illuminated_fraction = 1.0;
    atmosphere.lightning_flash = 0.9;
    scene.environment.atmosphere = Some(atmosphere);
    r.set_scene(&scene);
    let flash = fixture::draw(&mut r, &context, &requests, "weather-lightning-night");
    assert!(
        reference::pixel(&flash.hdr, 24, 16)[2] > moon[2] * 1.3,
        "夜间闪电应照亮天空"
    );
    atmosphere.lightning_flash = 0.;
    atmosphere.moon_direction_world = [1., 0., 0.];
    scene.environment.atmosphere = Some(atmosphere);
    r.set_scene(&scene);
    let away = fixture::draw(&mut r, &context, &requests, "weather-moon-outside-view");
    assert!(
        moon[0] > 15.0 * reference::pixel(&away.hdr, 24, 16)[0],
        "月盘必须跟随月亮方向"
    );
    atmosphere.sun_direction_world = direction;
    atmosphere.moon_direction_world = opposite;
    atmosphere.cloud_coverage = 0.82;
    scene.environment.atmosphere = Some(atmosphere);
    r.set_scene(&scene);
    let cloudy = fixture::draw(&mut r, &context, &requests, "weather-cloud-start");
    r.set_simulation_time_seconds(75.0).unwrap();
    let moved = fixture::draw(&mut r, &context, &requests, "weather-cloud-wind");
    assert_eq!(
        moved.hdr,
        fixture::encode(&mut r, &context, &requests)
            .submit(&context)
            .hdr,
        "暂停时钟应完全重现云形"
    );
    let mut different_cloud = 0;
    let mut different_wind = 0;
    for y in 0..32 {
        for x in 0..48 {
            let pixel = |bytes: &[u8]| reference::pixel(bytes, x, y);
            let clear = pixel(&noon.hdr);
            let start = pixel(&cloudy.hdr);
            let finish = pixel(&moved.hdr);
            for v in finish {
                assert!(v.is_finite());
            }
            if x < 16 {
                different_cloud += u32::from(start != clear);
                different_wind += u32::from(start != finish);
            }
            if x >= 32 {
                assert_eq!(clear, start);
                assert_eq!(start, finish);
            }
        }
    }
    assert!(
        different_cloud > 32 && different_wind > 32,
        "512天空像素的云覆盖/平移变化只有 {different_cloud}/{different_wind}"
    );
    // 云随风平移；相机移动相同位移观察到同一云。太阳和天空射线保持世界方向。
    for request in &mut requests[..2] {
        let camera = &mut request.view_camera.as_mut().unwrap().camera;
        for (i, d) in [(0, 900.), (2, -450.)] {
            camera.position[i] += d;
            camera.target.as_mut().unwrap()[i] += d;
        }
    }
    let followed = fixture::draw(&mut r, &context, &requests, "weather-cloud-follow-wind");
    let mut max_error = 0.0_f64;
    for y in 0..32 {
        for x in 0..32 {
            let a = reference::pixel(&followed.hdr, x, y);
            let b = reference::pixel(&cloudy.hdr, x, y);
            for i in 0..3 {
                max_error = max_error.max((a[i] - b[i]).abs());
            }
        }
    }
    assert!(max_error < 0.0008, "相机同风移动后云形漂移 {max_error}");
}
