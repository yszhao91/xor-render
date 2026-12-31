//! 同一网格左右半部测量真实导出粗糙度，雨雪地表状态按片元而非听者位置。
use super::*;
mod octants;
mod reprojection;
mod transparent;
mod wet_film;
use crate::canvas_scene::{
    CanvasAtmosphere, CanvasDiffuseTransfer, CanvasShelterShape, CanvasShelterVolume,
    CanvasWeatherShelter,
};
fn floor_scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut s, assets) = base::scene_assets();
    s.objects.truncate(1);
    s.lights.clear();
    let ground = &mut s.objects[0].material;
    ground.use_inline = true;
    ground.inline_surface.unlit = false;
    ground.inline_surface.base_color = [0.4, 0.6, 0.8, 1.];
    ground.inline_surface.roughness = 0.8;
    ground.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Opaque;
    ground.inline_textures = Default::default();
    s.environment.mode = EnvironmentMode::Preview;
    s.environment.atmosphere = Some(CanvasAtmosphere::default());
    (s, assets)
}

#[test]
#[ignore = "真实 GPU：同受光点的太阳转向、厚云和夜间对照，排除直射及显示曝光"]
fn diffuse_transfer_solar_changes_with_sun_and_clouds_not_camera_exposure() {
    use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
    let gpu = super::super::scene_msaa::fixture::context();
    let (mut s, assets) = floor_scene();
    s.objects[0].material.inline_surface.emissive_strength = 0.;
    let mut lamp = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    lamp.intensity = 80000.;
    s.lights.push(lamp);
    let old = CanvasDiffuseTransfer::new(
        [-20.; 3],
        [10.; 3],
        [4; 3],
        vec![Some([0.05, 0.04, 0.03, 0.8]); 64],
    )
    .unwrap();
    let solar = old
        .clone()
        .with_sun_transfer(vec![Some([0.12, 0., 0., 0., 0.1]); 64])
        .unwrap();
    let shelter = |grid| {
        Arc::new(
            CanvasWeatherShelter::new(vec![], vec![])
                .unwrap()
                .with_diffuse_transfer(Some(Arc::new(grid))),
        )
    };
    let a = shelter(old);
    let b = shelter(solar);
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &s, &assets);
    let mut delta = |tag: &str, sun: [f32; 3], coverage: f32| {
        // 接收平面法线为 +Z，以下灯位在切平面内。两次提交只改变传递表。
        s.lights[0].direction = sun.map(|x| -x);
        let sky = s.environment.atmosphere.as_mut().unwrap();
        sky.sun_direction_world = sun;
        sky.cloud_coverage = coverage;
        sky.cloud_density = 1.;
        sky.cloud_thickness_m = 1000.;
        sky.cloud_shadow_strength = 1.;
        let mut draw = |name: &str, table: Arc<CanvasWeatherShelter>| {
            s.environment.weather_shelter = Some(table);
            r.set_scene(&s);
            let c = fixture::draw(&mut r, &gpu, &s, &format!("transfer-{tag}-{name}"));
            let pixel = 16 * 64 + 32;
            assert_ne!(c.id(pixel), 0);
            let k = pixel * 8;
            half::f16::from_bits(u16::from_le_bytes([c.hdr[k], c.hdr[k + 1]])).to_f32()
        };
        draw("solar", b.clone()) - draw("sky", a.clone())
    };
    let angle = 20_f32.to_radians();
    let east = [angle.cos(), angle.sin(), 0.];
    let sunny = delta("east", east, 0.);
    let overcast = delta("overcast", east, 1.);
    assert!(
        sunny > 0. && overcast >= 0. && overcast < sunny * 0.2,
        "{sunny}/{overcast}"
    );
    assert_eq!(delta("west", [-east[0], east[1], 0.], 0.), 0.);
    assert_eq!(delta("night", [0., -1., 0.], 0.), 0.);
}
fn half_shelter(blocks_weather: bool, sky_visibility: f32) -> Arc<CanvasWeatherShelter> {
    Arc::new(
        CanvasWeatherShelter::new(
            vec![CanvasShelterVolume {
                center_m: [-5., 0., 0.],
                scale: [1.; 3],
                rotation_xyzw: [0., 0., 0., 1.],
                shape: CanvasShelterShape::Box {
                    half_extents_m: [5., 100., 100.],
                },
                blend_radius_m: 0.,
                exposure: 0.,
                affects_listener: false,
                blocks_weather,
                sky_visibility,
            }],
            vec![],
        )
        .unwrap(),
    )
}

#[test]
#[ignore = "真实GPU：局部天空反弹只改动态漫反射，未覆盖时和清除后逐像素保持原状"]
fn diffuse_transfer_samples_local_light_and_keeps_weather_surface() {
    let gpu = super::super::scene_msaa::fixture::context();
    let (mut s, assets) = floor_scene();
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &s, &assets);
    let before = fixture::draw(&mut r, &gpu, &s, "transfer-none");
    let capture = |origin, rgbv, canopy: bool| {
        let mut samples = vec![Some(rgbv); 64];
        // 下层为空，保证几何附近插值会剔除该层并归一，不能视作黑色。
        for (i, row) in samples.iter_mut().enumerate() {
            if (i / 4) % 4 == 1 {
                *row = None;
            }
        }
        let grid = CanvasDiffuseTransfer::new(origin, [10.; 3], [4; 3], samples).unwrap();
        let shelter = if canopy {
            (*half_shelter(false, 0.15)).clone()
        } else {
            CanvasWeatherShelter::new(vec![], vec![]).unwrap()
        };
        Some(Arc::new(shelter.with_diffuse_transfer(Some(grid.into()))))
    };
    let red = [0.85, 0., 0., 0.];
    let green = [0., 0.85, 0., 0.];
    s.environment.weather_shelter = capture([200.; 3], red, false);
    r.set_scene(&s);
    let outside = fixture::draw(&mut r, &gpu, &s, "transfer-outside");
    assert_eq!(before.rgba, outside.rgba);
    for canopy in [false, true] {
        s.environment.weather_shelter = capture([-20.; 3], red, canopy);
        r.set_scene(&s);
        let a = fixture::draw(&mut r, &gpu, &s, &format!("transfer-red-canopy-{canopy}"));
        s.environment.weather_shelter = capture([-20.; 3], green, canopy);
        r.set_scene(&s);
        let b = fixture::draw(&mut r, &gpu, &s, &format!("transfer-green-canopy-{canopy}"));
        assert_eq!(before.raw[1], a.raw[1]);
        assert_eq!(a.raw[1], b.raw[1]);
        let mut changed = 0;
        for i in 0..64 * 32 {
            let p = 4 * i;
            if before.id(i) == 0 {
                assert_eq!(&before.rgba[p..p + 4], &a.rgba[p..p + 4]);
                assert_eq!(&before.rgba[p..p + 4], &b.rgba[p..p + 4]);
            } else if a.rgba[p] > b.rgba[p] && b.rgba[p + 1] > a.rgba[p + 1] {
                changed += 1;
            }
        }
        assert!(
            changed > 20,
            "遮蔽体 {canopy}，颜色互换的有效片元 {changed}"
        );
    }
    s.environment.weather_shelter = None;
    r.set_scene(&s);
    assert_eq!(
        before.rgba,
        fixture::draw(&mut r, &gpu, &s, "transfer-clear").rgba
    );
}
#[test]
#[ignore = "真实GPU：半边遮蔽的地表干湿、主着色和Roughness AOV读取一致"]
fn half_sheltered_lit_surface_keeps_dry_roughness_outdoors_gets_wet() {
    let gpu = super::super::scene_msaa::fixture::context();
    let (mut s, assets) = floor_scene();
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &s, &assets);
    let dry = fixture::draw(&mut r, &gpu, &s, "shelter-floor-dry");
    s.environment.atmosphere.as_mut().unwrap().wetness = 1.;
    r.set_scene(&s);
    let wet = fixture::draw(&mut r, &gpu, &s, "shelter-floor-wet");
    s.environment.weather_shelter = Some(half_shelter(true, 1.));
    r.set_scene(&s);
    let mixed = fixture::draw(&mut r, &gpu, &s, "shelter-floor-half");
    let mut dry_count = 0;
    let mut wet_count = 0;
    for i in 0..64 * 32 {
        if mixed.id(i) == 0 {
            continue;
        }
        let get = |c: &capture::Capture| {
            let b = &c.raw[1][i * 8 + 6..i * 8 + 8];
            half::f16::from_bits(u16::from_le_bytes([b[0], b[1]])).to_f32()
        };
        let (d, w, m) = (get(&dry), get(&wet), get(&mixed));
        assert!(d > w + 0.04, "同一受照表面室外水膜应降低粗糙度 {d}/{w}");
        let delta = &mixed.rgba[i * 4..i * 4 + 4];
        if (d - m).abs() < 0.002 {
            dry_count += 1;
            assert_eq!(delta, &dry.rgba[i * 4..i * 4 + 4]);
        } else {
            wet_count += 1;
            assert!((w - m).abs() < 0.002);
            assert_eq!(delta, &wet.rgba[i * 4..i * 4 + 4]);
        }
    }
    assert!(
        dry_count > 10 && wet_count > 10,
        "应同时看到有顶地面和外面地面：{dry_count}/{wet_count}"
    );
}

#[test]
#[ignore = "真实GPU：遮光而不遮雨，晴雨天均只压暗区域内地面，法线和粗糙度不变"]
fn optical_shelter_changes_only_sky_light_on_dry_and_wet_receivers() {
    let gpu = super::super::scene_msaa::fixture::context();
    let (mut s, assets) = floor_scene();
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &s, &assets);
    for (tag, wetness) in [("dry", 0.), ("wet", 1.)] {
        s.environment.atmosphere.as_mut().unwrap().wetness = wetness;
        s.environment.weather_shelter = None;
        r.set_scene(&s);
        let open = fixture::draw(&mut r, &gpu, &s, &format!("shelter-{tag}-open"));
        s.environment.weather_shelter = Some(half_shelter(false, 0.15));
        r.set_scene(&s);
        let shade = fixture::draw(&mut r, &gpu, &s, &format!("shelter-{tag}-canopy"));
        assert_eq!(open.raw[1], shade.raw[1]);
        let (mut darker, mut same) = (0, 0);
        for i in 0..64 * 32 {
            let original = &open.rgba[4 * i..4 * i + 3];
            let shaded = &shade.rgba[4 * i..4 * i + 3];
            if open.id(i) == 0 {
                assert_eq!(original, shaded);
            } else if original == shaded {
                same += 1;
            } else {
                assert!(shaded.iter().zip(original).all(|(a, b)| a <= b));
                darker += 1;
            }
        }
        assert!(
            darker > 10 && same > 10,
            "{tag} 遮蔽/露天像素 {darker}/{same}"
        );
    }
}
