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
        let mut draw = |shift: f32, step: &str| {
            s.environment
                .atmosphere
                .as_mut()
                .unwrap()
                .cloud_wind_offset_xz_m = [shift, 0.];
            r.set_scene(&s);
            let c = fixture::draw(&mut r, &gpu, &s, &format!("transfer-{tag}-{step}-{shift}"));
            let p = 16 * 64 + 32;
            assert_ne!(c.id(p), 0);
            let k = p * 8;
            // hdr_units.wgsl 将场景线性量除以 64 写入 16F。
            half::f16::from_bits(u16::from_le_bytes([c.hdr[k], c.hdr[k + 1]])).to_f32() * 64.
        };
        // 中层噪声主体在格 x=2 约 0.16，在格 x=−1 约 0.70，跨过密度过渡带。
        let clear = draw(4800., "first");
        let covered = draw(-2400., "covered");
        assert_eq!(draw(4800., "restored"), clear);
        clear - covered
    };
    assert_eq!(compare("legacy", old), 0.);
    let delta = compare("octants", current);
    assert!(delta > 0.01, "中点投影云隙未改变线性回弹，差值 {delta}");
}

/// 固定正面法线、无云，太阳在背后，主图差异仅来自间接光。
/// 受光点横跨一对 X 格心，左格为空，右格单独归一后应与两侧有效完全一致。
#[test]
#[ignore = "真实 GPU：对角方位两侧连续，单侧空格与完整邻域等价"]
fn diffuse_transfer_octants_pairs_keep_diagonal_continuity_and_skip_nulls() {
    let gpu = super::super::super::scene_msaa::fixture::context();
    let (mut s, assets) = floor_scene();
    s.objects[0].material.inline_surface.emissive_strength = 0.;
    let mut lamp = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    lamp.intensity = 80_000.;
    s.lights.push(lamp);
    let table = |hole| {
        let mut sky = vec![Some([0.0625, 0.03125, 0.03125, 0.75]); 64];
        let mut dirs = vec![Some([0., 0., 0., 0., 0., 0., 0., 0.125, 0.]); 64];
        if hole {
            for i in (1..64).step_by(4) {
                sky[i] = None;
                dirs[i] = None;
            }
        }
        let grid = CanvasDiffuseTransfer::new([-20.; 3], [10.; 3], [4; 3], sky)
            .unwrap()
            .with_sun_octants(dirs)
            .unwrap();
        let sphere = CanvasShelterVolume {
            center_m: [0.; 3],
            scale: [1.; 3],
            rotation_xyzw: [0., 0., 0., 1.],
            shape: CanvasShelterShape::Sphere { radius_m: 2. },
            blend_radius_m: 0.5,
            exposure: 1.,
            affects_listener: false,
            blocks_weather: false,
            sky_visibility: 0.65,
        };
        Arc::new(
            CanvasWeatherShelter::new(vec![sphere], vec![])
                .unwrap()
                .with_diffuse_transfer(Some(grid.into())),
        )
    };
    let full = table(false);
    let sparse = table(true);
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &s, &assets);
    let mut sample = |tag: &str, angle: f32, light: Arc<CanvasWeatherShelter>| {
        let (z, x) = angle.to_radians().sin_cos();
        let v = [x * 0.75_f32.sqrt(), 0.5, z * 0.75_f32.sqrt()];
        s.environment
            .atmosphere
            .as_mut()
            .unwrap()
            .sun_direction_world = v;
        s.lights[0].direction = v.map(|c| -c);
        s.environment.weather_shelter = Some(light);
        r.set_scene(&s);
        let c = fixture::draw(&mut r, &gpu, &s, &format!("transfer-pairs-{tag}"));
        let pixel = 16 * 64 + 32;
        assert_ne!(c.id(pixel), 0);
        let k = pixel * 8;
        half::f16::from_bits(u16::from_le_bytes([c.hdr[k], c.hdr[k + 1]])).to_f32() * 64.
    };
    let at = sample("both", 225., full);
    let sparse_at = sample("single", 225., sparse.clone());
    let before = sample("before", 224.98, sparse.clone());
    let after = sample("after", 225.02, sparse.clone());
    let off = sample("off", 180., sparse);
    assert!(at - off > 0.01, "斜向未响应 {at}/{off}");
    // HDR16F 相邻量化容差。方向换区不能误读另一对角轴或引入空格漏光。
    for v in [sparse_at, before, after] {
        assert!((v - at).abs() < 0.001, "相邻角度或稀疏格不连续 {v}/{at}");
    }
}
