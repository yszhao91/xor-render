use super::*;
fn volume(shape: CanvasShelterShape) -> CanvasShelterVolume {
    CanvasShelterVolume {
        center_m: [0.; 3],
        rotation_xyzw: [0., 0., 0., 1.],
        scale: [1.; 3],
        shape,
        blend_radius_m: 0.,
        exposure: 0.5,
        affects_listener: true,
        blocks_weather: true,
    }
}
fn portal(id: &str) -> CanvasWeatherPortal {
    CanvasWeatherPortal {
        id: id.into(),
        forward_world: [-1., 0., 0.],
        center_m: [2., 0., 0.],
        range_m: 4.,
        falloff_exponent: 2.,
        directional: 0.8,
        global: 0.4,
    }
}
#[test]
fn queries_original_world_and_uses_local_rotated_scaled_blend() {
    let mut v = volume(CanvasShelterShape::Box {
        half_extents_m: [1., 2., 3.],
    });
    v.center_m = [1e9, 0., 1e9];
    v.scale = [2., 1., 1.];
    v.blend_radius_m = 0.5;
    let q = std::f32::consts::FRAC_1_SQRT_2;
    v.rotation_xyzw = [0., q, 0., q];
    let s = CanvasWeatherShelter::new(vec![v], vec![]).unwrap();
    assert_eq!(s.precipitation_exposure_at([1e9 + 2., 0., 1e9]), 0.);
    assert!((s.precipitation_exposure_at([1e9, 0., 1e9 + 1.5]) - 0.5).abs() < 2e-5);
    assert_eq!(s.precipitation_exposure_at([1e9, 0., 1e9 + 2.01]), 1.);
    let restored: CanvasWeatherShelter =
        serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(restored, s);
    assert_eq!(restored.precipitation_exposure_at([1e9 + 2., 0., 1e9]), 0.);
}
#[test]
fn independent_particle_and_sound_flags_multiply_volumes_and_sum_visible_openings() {
    let mut sphere = volume(CanvasShelterShape::Sphere { radius_m: 3. });
    sphere.blocks_weather = false;
    let mut capsule = volume(CanvasShelterShape::Capsule {
        radius_m: 0.5,
        half_height_m: 2.,
    });
    capsule.blocks_weather = false;
    let mut rain_only = volume(CanvasShelterShape::Sphere { radius_m: 0.5 });
    rain_only.affects_listener = false;
    rain_only.center_m = [0., 5., 0.];
    let s = CanvasWeatherShelter::new(
        vec![sphere, capsule, rain_only],
        vec![portal("door"), portal("window")],
    )
    .unwrap();
    assert_eq!(s.blocking_volume_count(), 1);
    assert_eq!(s.precipitation_exposure_at([0.; 3]), 1.);
    assert_eq!(s.precipitation_exposure_at([0., 5., 0.]), 0.);
    let closed = s.listener_exposure_at([0.; 3], |_, _, _| false);
    assert_eq!(closed.global, 0.25);
    assert_eq!(closed.directional, [0.25; 4]);
    let mut rays = 0;
    let partially_open = s.listener_exposure_at([0.; 3], |a, b, id| {
        rays += 1;
        assert_eq!(a, [0.; 3]);
        assert_eq!(b, [2., 0., 0.]);
        id == "door"
    });
    assert_eq!(rays, 2);
    assert!((partially_open.global - 0.35).abs() < 1e-6);
    assert_eq!(partially_open.directional, [0.45, 0.25, 0.25, 0.25]);
    let open = s.listener_exposure_at([0.; 3], |_, _, _| true);
    assert!((open.global - 0.45).abs() < 1e-6);
    assert!((open.directional[0] - 0.65).abs() < 1e-6);
    assert_eq!(
        s.listener_exposure_at([0., 3., 0.], |_, _, _| false).global,
        0.5
    );
    assert_eq!(
        s.listener_exposure_at([9., 0., 0.], |_, _, _| panic!("室外无门窗射线")),
        Default::default()
    );
}
#[test]
fn author_rejects_invalid_shapes_and_duplicate_portals() {
    let s = CanvasWeatherShelter::new(vec![], vec![]).unwrap();
    assert_eq!(s.precipitation_exposure_at([0.; 3]), 1.);
    assert!(CanvasWeatherShelter::new(vec![], vec![portal("one"), portal("one")]).is_err());
    let mut v = volume(CanvasShelterShape::Capsule {
        radius_m: 1.,
        half_height_m: 0.5,
    });
    assert!(CanvasWeatherShelter::new(vec![v.clone()], vec![]).is_err());
    v.shape = CanvasShelterShape::Sphere { radius_m: 1. };
    v.scale[2] = 0.;
    assert!(CanvasWeatherShelter::new(vec![v], vec![]).is_err());
}
