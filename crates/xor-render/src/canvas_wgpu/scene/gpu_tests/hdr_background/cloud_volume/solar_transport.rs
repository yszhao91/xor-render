//! 同一视线每个样点的R/B完全相同，只改变斜向太阳与云之间的体素，隔离真实云内遮光。
use super::*;
fn formation(revision: u64, blocker: u8) -> RenderAssetSnapshot {
    assets(revision, |x, _, _| {
        [
            if (1..=10).contains(&x) { blocker } else { 132 },
            0,
            140,
            255,
        ]
    })
}
#[test]
#[ignore = "真实GPU：只增加光源侧密度，同一视线的云变暗，反向太阳与晴天保持原读数"]
fn cloud_interior_is_shadowed_only_by_voxels_towards_the_sun() {
    // 两节点和三节点都要验证遮光方向，覆盖雷雨采用的最高采样档。
    for steps in [6, 16] {
        verify_sun_path(steps);
    }
}

fn verify_sun_path(steps: u8) {
    let context = super::super::super::scene_msaa::fixture::context();
    let mut atmosphere = CanvasAtmosphere {
        sun_direction_world: [0.8660254, 0.5, 0.],
        cloud_coverage: 0.7,
        cloud_density: 1.,
        cloud_base_height_m: 300.,
        cloud_thickness_m: 1400.,
        cloud_view_steps: steps,
        wind_xz_mps: [0.; 2],
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.atmosphere = Some(atmosphere);
    scene.environment.cloud_formation_texture = Some(KEY.into());
    let mut renderer = fixture::renderer(&context, &scene, &formation(1, 0));
    let mut views = fixture::views();
    views[1].view_camera.as_mut().unwrap().camera = fixture::camera([0., 0.99, -0.14], true);
    let measure = |r: &mut WgpuCanvasRenderer, version, block, label| {
        r.set_assets(&formation(version, block));
        let frame = fixture::draw(r, &context, &views, label);
        reference::pixel(&frame.hdr, 24, 16)[1]
    };
    let open = measure(&mut renderer, 1, 0, "cloud-open-sun");
    let screened = measure(&mut renderer, 2, 252, "cloud-obstructed-sun");
    assert!(
        open > 1.03 * screened,
        "只增太阳光程上的密度应降低云内照明：{open}/{screened}"
    );
    atmosphere.sun_direction_world[0] *= -1.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let a = measure(&mut renderer, 3, 0, "cloud-opposite-open");
    let b = measure(&mut renderer, 4, 252, "cloud-opposite-screen");
    assert_eq!(a, b, "反向光程与视线均未触碰改动体素");
    atmosphere.cloud_coverage = 0.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let a = measure(&mut renderer, 5, 0, "cloud-clear-open");
    let b = measure(&mut renderer, 6, 252, "cloud-clear-screen");
    assert_eq!(a, b, "晴空不因云体的内容变化");
}
