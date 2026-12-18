//! 固定太阳、受光点和云量，仅平移风相位。在直射余弦为零的表面检查回弹。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};

#[test]
#[ignore = "真实 GPU：同一天空覆盖度下云隙移动只更新新版的回弹"]
fn diffuse_transfer_octants_local_cloud_phase_relights_fixed_receiver() {
    let gpu = super::super::super::scene_msaa::fixture::context();
    let (mut s, assets) = floor_scene();
    s.objects[0].material.inline_surface.emissive_strength = 0.;
    let mut lamp = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    lamp.direction = [0., -1., 0.];
    lamp.intensity = 80_000.;
    s.lights.push(lamp);
    let sky = s.environment.atmosphere.as_mut().unwrap();
    sky.sun_direction_world = [0., 1., 0.];
    sky.cloud_coverage = 0.62;
    sky.cloud_density = 1.;
    sky.cloud_thickness_m = 1000.;
    sky.cloud_shadow_strength = 1.;
    let base = CanvasDiffuseTransfer::new(
        [-20.; 3],
        [10.; 3],
        [4; 3],
        vec![Some([0.0625, 0.03125, 0.03125, 0.75]); 64],
    )
    .unwrap();
    let current = base
        .clone()
        .with_sun_octants(vec![Some([0.2; 9]); 64])
        .unwrap();
    let old = base.with_sun_transfer(vec![Some([0.2; 5]); 64]).unwrap();
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &s, &assets);
    let mut compare = |tag: &str, grid| {
        s.environment.weather_shelter = Some(Arc::new(
            CanvasWeatherShelter::new(vec![], vec![])
                .unwrap()
                .with_diffuse_transfer(Some(Arc::new(grid))),
        ));
        let mut draw = |shift: f32| {
            s.environment
                .atmosphere
                .as_mut()
                .unwrap()
                .cloud_wind_offset_xz_m = [shift, 0.];
            r.set_scene(&s);
            let c = fixture::draw(&mut r, &gpu, &s, &format!("transfer-{tag}-{shift}"));
            let p = 16 * 64 + 32;
            assert_ne!(c.id(p), 0);
            let k = p * 8;
            // hdr_units.wgsl 将场景线性量除以 64 写入 16F。
            half::f16::from_bits(u16::from_le_bytes([c.hdr[k], c.hdr[k + 1]])).to_f32() * 64.
        };
        // 中层噪声主体在格 x=2 约 0.16，在格 x=−1 约 0.70，跨过密度过渡带。
        let clear = draw(4800.);
        let covered = draw(-2400.);
        assert_eq!(draw(4800.), clear);
        clear - covered
    };
    assert_eq!(compare("legacy", old), 0.);
    let delta = compare("octants", current);
    assert!(delta > 0.01, "中点投影云隙未改变线性回弹，差值 {delta}");
}
