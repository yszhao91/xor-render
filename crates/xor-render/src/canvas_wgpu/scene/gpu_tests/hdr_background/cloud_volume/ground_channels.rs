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

#[test]
#[ignore = "真实GPU：中性云体应随云量从稀疏到半覆盖逐步削弱直射光"]
fn middle_coverage_preserves_midrange_cloud_density() {
    let context = super::super::super::scene_msaa::fixture::context();
    let mut scene = CanvasSceneSnapshot::default();
    let mut receiver = CanvasSceneObject::new("neutral-ground", CanvasSceneShape::Cube);
    receiver.scale = [30., 1., 30.];
    scene.objects.push(receiver);
    let mut sun = CanvasSceneLight::new("day", CanvasLightKind::Directional);
    sun.direction = [0., -1., 0.];
    sun.intensity = 50_000.;
    scene.lights.push(sun);
    let mut sky = CanvasAtmosphere {
        sun_direction_world: [0., 1., 0.],
        cloud_base_height_m: 600.,
        cloud_thickness_m: 700.,
        cloud_density: 0.92,
        cloud_shadow_strength: 1.,
        ..Default::default()
    };
    scene.environment.cloud_formation_texture = Some(KEY.into());
    scene.environment.atmosphere = Some(sky);
    let mut renderer = fixture::renderer(&context, &scene, &assets(1, |_, _, _| [128; 4]));
    let mut views = fixture::views();
    let cam = &mut views[1].view_camera.as_mut().unwrap().camera;
    cam.position = [0., 6., 3.];
    cam.target = Some([0., 0., 0.]);
    // 云层自身也会增加漫射天空亮度。每个云量都取关闭与开启云影两次回读，
    // 两帧只有直射云影不同，以差值消去与覆盖度相关的环境项。
    let mut shadow_loss = |coverage, label: &str| {
        sky.cloud_coverage = coverage;
        let mut measure = |strength, tag: &str| {
            sky.cloud_shadow_strength = strength;
            scene.environment.atmosphere = Some(sky);
            renderer.set_scene(&scene);
            let frame = fixture::draw(&mut renderer, &context, &views, &format!("{label}-{tag}"));
            reference::pixel(&frame.hdr, 24, 16)[1]
        };
        measure(0., "clear") - measure(1., "shadow")
    };
    let few = shadow_loss(0.1, "cloud-few");
    let broken = shadow_loss(0.5, "cloud-broken");
    let thick = shadow_loss(1., "cloud-thick");
    assert!(
        few.abs() < 0.00005 && broken > 0.0003 && thick > broken * 1.05,
        "{few} {broken} {thick}"
    );
}
