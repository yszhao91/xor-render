//! 真 GPU 同一相机的晴/雨/雪、暂停和 CAD 视图隔离验证。
use super::*;
use crate::canvas_scene::CanvasAtmosphere;

#[test]
#[ignore = "真实GPU：雨雪实例和世界空间运动的 HDR 回读"]
fn precipitation_changes_scene_pixels_preserves_cad_and_stops_when_dry() {
    let context = super::super::data_layers::fixture::context(true);
    let assets = fixture::assets(1);
    let mut atmosphere = CanvasAtmosphere::default();
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.atmosphere = Some(atmosphere);
    let mut renderer = fixture::renderer(&context, &scene, &assets);
    let views = fixture::views();
    let dry = fixture::draw(&mut renderer, &context, &views, "precip-dry");
    atmosphere.rain = 1.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let rain = fixture::draw(&mut renderer, &context, &views, "precip-rain");
    renderer.set_simulation_time_seconds(0.62).unwrap();
    let moving = fixture::draw(&mut renderer, &context, &views, "precip-moving");
    let paused = fixture::draw(&mut renderer, &context, &views, "precip-paused");
    assert_eq!(moving.hdr, paused.hdr);
    atmosphere.rain = 0.;
    atmosphere.snow = 1.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let snow = fixture::draw(&mut renderer, &context, &views, "precip-snow");
    atmosphere.snow = 0.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let cleared = fixture::draw(&mut renderer, &context, &views, "precip-cleared");
    assert_eq!(dry.hdr, cleared.hdr);
    for (a, b) in [
        (&rain.hdr, &dry.hdr),
        (&snow.hdr, &dry.hdr),
        (&rain.hdr, &moving.hdr),
        (&snow.hdr, &moving.hdr),
    ] {
        let mut changed = 0;
        for y in 0..32 {
            for x in 0..48 {
                let first = reference::pixel(a, x, y);
                let second = reference::pixel(b, x, y);
                assert!(first.into_iter().chain(second).all(f64::is_finite));
                if x >= 32 {
                    assert_eq!(first, second);
                } else {
                    changed += u32::from(first != second);
                }
            }
        }
        assert!(changed > 0, "雨、雪或时间变化必须体现在场景输出像素");
    }
}
