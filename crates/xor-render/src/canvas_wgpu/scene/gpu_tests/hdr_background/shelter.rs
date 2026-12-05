//! 同一时间和相机比较雨雪：屋内无粒子，屋外仍可见；在途命令保持旧空间表。
use super::*;
use crate::canvas_scene::{
    CanvasAtmosphere, CanvasShelterShape, CanvasShelterVolume, CanvasWeatherShelter,
};
fn room(x: f64) -> Arc<CanvasWeatherShelter> {
    Arc::new(
        CanvasWeatherShelter::new(
            vec![CanvasShelterVolume {
                center_m: [x, 0., 0.],
                rotation_xyzw: [0., 0., 0., 1.],
                scale: [1.; 3],
                shape: CanvasShelterShape::Box {
                    half_extents_m: [20.; 3],
                },
                blend_radius_m: 0.,
                exposure: 0.,
                affects_listener: false,
                blocks_weather: true,
            }],
            vec![],
        )
        .unwrap(),
    )
}
#[test]
#[ignore = "真实GPU：单盒112字节、超预算回滚，双观察点雨雪空间遮断与在途旧帧保活"]
fn indoor_rain_and_snow_keep_outside_particles_and_previous_bindings() {
    let gpu = super::super::scene_msaa::fixture::context();
    let mut views = fixture::views();
    for (i, view) in views[..2].iter_mut().enumerate() {
        let c = &mut view.view_camera.as_mut().unwrap().camera;
        let x = 80. * i as f32;
        *c = fixture::camera([x, 0., -1.], false);
        c.position = [x, 0., 0.];
    }
    let mut s = CanvasSceneSnapshot::default();
    let mut a = CanvasAtmosphere::default();
    s.environment.atmosphere = Some(a);
    let mut r = fixture::renderer(&gpu, &s, &Default::default());
    let dry = fixture::draw(&mut r, &gpu, &views, "shelter-dry");
    for snow in [false, true] {
        a.rain = if snow { 0. } else { 1. };
        a.snow = if snow { 1. } else { 0. };
        s.environment.atmosphere = Some(a);
        s.environment.weather_shelter = None;
        r.set_scene(&s);
        let open = fixture::encode(&mut r, &gpu, &views).submit(&gpu);
        let budget = r.scene.environment.budget.clone();
        let fill = budget
            .reserve(budget.limit_bytes() - budget.used_bytes() - 111)
            .unwrap();
        s.environment.weather_shelter = Some(room(0.));
        r.set_scene(&s);
        let denied = super::super::scene_msaa::fixture::encode(
            &mut r,
            &gpu,
            fixture::EXTENT,
            &views,
            1,
            true,
            true,
        );
        assert!(matches!(
            denied,
            Err(
                crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded {
                    requested_bytes: 112,
                    ..
                }
            )
        ));
        assert_eq!(r.scene.graph.shelter_allocation(), None);
        drop(fill);
        let first = fixture::encode(&mut r, &gpu, &views);
        let (first_id, size) = r.scene.graph.shelter_allocation().unwrap();
        assert_eq!(size, 112);
        s.environment.weather_shelter = Some(room(80.));
        r.set_scene(&s);
        let second = fixture::encode(&mut r, &gpu, &views);
        assert_ne!(r.scene.graph.shelter_allocation().unwrap().0, first_id);
        let first = first.submit(&gpu);
        let second = second.submit(&gpu);
        let mut wet_pixels = [0u32; 2];
        for y in 0..32 {
            for x in 0..32 {
                let dry = reference::pixel(&dry.hdr, x, y);
                let open = reference::pixel(&open.hdr, x, y);
                wet_pixels[(x / 16) as usize] += u32::from(dry != open);
                assert_eq!(
                    reference::pixel(&first.hdr, x, y),
                    if x < 16 { dry } else { open }
                );
                assert_eq!(
                    reference::pixel(&second.hdr, x, y),
                    if x < 16 { open } else { dry }
                );
            }
        }
        assert!(
            wet_pixels.into_iter().all(|n| n > 0),
            "所有露天观察点都必须有真实粒子"
        );
    }
}
#[test]
#[ignore = "真实低限GPU：无天气区域场景保持原能力，显式区域请求收到可解释的错误"]
fn low_limit_shelter_rejects_only_authored_blocking_volumes() {
    let gpu = super::super::data_layers::fixture::context(true);
    let mut s = CanvasSceneSnapshot::default();
    s.environment.atmosphere = Some(CanvasAtmosphere {
        rain: 1.,
        ..Default::default()
    });
    let mut r = fixture::renderer(&gpu, &s, &Default::default());
    let v = fixture::views();
    let old = fixture::encode(&mut r, &gpu, &v).submit(&gpu);
    s.environment.weather_shelter = Some(room(0.));
    r.set_scene(&s);
    let err =
        super::super::scene_msaa::fixture::encode(&mut r, &gpu, fixture::EXTENT, &v, 1, true, true);
    assert!(
        matches!(err,Err(crate::canvas_wgpu::CanvasRenderError::InvalidEnvironment{reason}) if reason.contains("天气遮蔽"))
    );
    s.environment.weather_shelter = None;
    r.set_scene(&s);
    assert_eq!(old.hdr, fixture::encode(&mut r, &gpu, &v).submit(&gpu).hdr);
}
