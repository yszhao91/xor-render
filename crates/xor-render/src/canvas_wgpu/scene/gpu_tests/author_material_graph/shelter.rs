//! 同一网格左右半部测量真实导出粗糙度，雨雪地表状态按片元而非听者位置。
use super::*;
use crate::canvas_scene::{
    CanvasAtmosphere, CanvasShelterShape, CanvasShelterVolume, CanvasWeatherShelter,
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
