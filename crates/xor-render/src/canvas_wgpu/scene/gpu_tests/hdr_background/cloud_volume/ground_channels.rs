//! 用中间密度的局部纹理单独修改R或B，地物阴影必须响应两个源通道。
use super::*;

fn authored(revision: u64, red: u8, blue: u8) -> RenderAssetSnapshot {
    assets(revision, |x, y, z| {
        let pattern = ((x + 2 * y + 3 * z) % 5) as u8;
        [red + pattern, 55, blue + pattern, 255]
    })
}

#[test]
#[ignore = "真实GPU：相同地面与太阳，云形R主体、B云底各自改变地面直射"]
fn ground_direct_light_responds_independently_to_cloud_body_and_floor() {
    let context = super::super::super::scene_msaa::fixture::context();
    let mut scene = CanvasSceneSnapshot::default();
    let mut receiver = CanvasSceneObject::new("cloud direct receiver", CanvasSceneShape::Cube);
    receiver.scale = [30., 1., 30.];
    scene.objects.push(receiver);
    let mut sun = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    sun.direction = [0., -1., 0.];
    sun.intensity = 50_000.;
    scene.lights.push(sun);
    scene.environment.atmosphere = Some(CanvasAtmosphere {
        sun_direction_world: [0., 1., 0.],
        cloud_coverage: 0.65,
        cloud_density: 0.85,
        cloud_base_height_m: 300.,
        cloud_thickness_m: 700.,
        cloud_shadow_strength: 1.,
        ..Default::default()
    });
    scene.environment.cloud_formation_texture = Some(KEY.into());
    let base = authored(1, 132, 80);
    let mut renderer = fixture::renderer(&context, &scene, &base);
    let mut views = fixture::views();
    let ground = &mut views[1].view_camera.as_mut().unwrap().camera;
    ground.position = [0., 6., 3.];
    ground.target = Some([0., 0., 0.]);
    let measure = |r: &mut WgpuCanvasRenderer, key| {
        let capture = fixture::draw(r, &context, &views, key);
        reference::pixel(&capture.hdr, 24, 16)[1]
    };
    let original = measure(&mut renderer, "cloud-channels-reference");
    renderer.set_assets(&authored(2, 148, 80));
    let red = measure(&mut renderer, "cloud-channels-body");
    renderer.set_assets(&authored(3, 132, 176));
    let blue = measure(&mut renderer, "cloud-channels-floor");
    assert!(
        original > red * 1.02 && original > blue * 1.005,
        "地面直射未能分别响应两个通道：原={original}、改变R={red}、改变B={blue}"
    );
}
