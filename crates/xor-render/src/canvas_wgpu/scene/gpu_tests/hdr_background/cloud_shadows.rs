//! 通过真正Builtin Lit接收体回读云影和闪电；背景颜色变化无法替代该覆盖。
use super::*;
use crate::canvas_scene::{
    CanvasAtmosphere, CanvasLightKind, CanvasSceneLight, CanvasSceneObject, CanvasSceneShape,
};

#[test]
#[ignore = "真实GPU：方向光切换两面，验证纹理A只重分配漫反射，不改变几何覆盖"]
fn thin_diffuse_transfers_direct_energy_without_opening_a_hole() {
    use crate::production::{RenderTextureAsset, RenderTextureMip};
    let context = super::super::data_layers::fixture::context(true);
    let assets = RenderAssetSnapshot {
        textures: vec![RenderTextureAsset {
            key: "pigment".into(),
            revision: 1,
            srgb: true,
            cooked_bc7: None,
            mip_provenance: Some(
                xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::Color {
                    alpha: xor_asset::TextureAlphaFilter::Independent,
                })
                .unwrap(),
            ),
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: vec![225, 210, 173, 128].into(),
            }],
        }],
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot::default();
    let mut sheet = CanvasSceneObject::new("thin-sheet", CanvasSceneShape::Cube);
    sheet.scale = [30., 0.05, 30.];
    sheet.material.use_inline = true;
    sheet.material.inline_surface.double_sided = true;
    sheet.material.inline_surface.roughness = 0.8;
    sheet.material.inline_textures.base_color = Some("pigment".into());
    scene.objects.push(sheet);
    let mut sun = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    sun.intensity = 50_000.;
    sun.direction = [0., -1., 0.];
    scene.lights.push(sun);
    let mut renderer = fixture::renderer(&context, &scene, &assets);
    let mut requests = fixture::views();
    let camera = &mut requests[1].view_camera.as_mut().unwrap().camera;
    camera.position = [0., 6., 3.];
    camera.target = Some([0., 0., 0.]);
    let mut sample = |vertical, enabled| {
        scene.lights[0].direction[1] = vertical;
        scene.objects[0].material.thin_diffuse_from_alpha = enabled;
        renderer.set_scene(&scene);
        let capture = fixture::encode(&mut renderer, &context, &requests).submit(&context);
        reference::pixel(&capture.hdr, 24, 16)
    };
    let front = sample(-1., false);
    let partial = sample(-1., true);
    let back = sample(1., false);
    let through = sample(1., true);
    for pixel in [front, partial, back, through] {
        assert_eq!(pixel[3], 1.);
    }
    for c in 0..3 {
        let loss = front[c] - partial[c];
        let gain = through[c] - back[c];
        assert!(
            loss > 0. && gain > 0. && (loss - gain).abs() < 0.02 * loss,
            "通道{c}，前面减少{loss}，背面增加{gain}"
        );
    }
}

#[test]
#[ignore = "真实GPU：云影衰减天空方向灯，闪电照亮不透明地表，同帧局部布局不变"]
fn cloud_shadows_and_lightning_reach_lit_surfaces() {
    let context = super::super::data_layers::fixture::context(true);
    let mut scene = CanvasSceneSnapshot::default();
    let mut ground = CanvasSceneObject::new("diffuse-receiver", CanvasSceneShape::Cube);
    ground.scale = [30., 1., 30.];
    scene.objects.push(ground);
    let mut sun = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    sun.direction = [0., -1., 0.];
    sun.intensity = 50_000.;
    scene.lights.push(sun);
    let mut atmosphere = CanvasAtmosphere {
        sun_direction_world: [0., 1., 0.],
        cloud_density: 1.,
        cloud_coverage: 1.,
        cloud_shadow_strength: 0.,
        cloud_thickness_m: 1800.,
        ..Default::default()
    };
    scene.environment.atmosphere = Some(atmosphere);
    let mut renderer = fixture::renderer(&context, &scene, &Default::default());
    let mut requests = fixture::views();
    for v in &mut requests[..2] {
        let camera = &mut v.view_camera.as_mut().unwrap().camera;
        camera.position = [0., 6., 3.];
        camera.target = Some([0., 0., 0.]);
    }
    let gather = |r: &mut WgpuCanvasRenderer, label| {
        let capture = fixture::draw(r, &context, &requests, label);
        reference::pixel(&capture.hdr, 24, 16)
    };
    let lit = gather(&mut renderer, "weather-surface-no-cloud-shadow");
    atmosphere.cloud_shadow_strength = 1.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let shadow = gather(&mut renderer, "weather-surface-cloud-shadow");
    assert!(
        lit[1] > shadow[1] * 1.1,
        "实际GPU中心地物未接受云阴影 {lit:?} / {shadow:?}"
    );
    atmosphere.lightning_flash = 1.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let flash = gather(&mut renderer, "weather-surface-lightning");
    assert!(
        flash[2] > shadow[2] + 0.0001,
        "不透明受光材质未响应放电 {shadow:?} / {flash:?}"
    );
}

#[test]
#[ignore = "真实GPU：隔离直接光，分别核验云天漫射与低粗糙度表面的天空反射"]
fn cloudy_sky_lights_diffuse_ground_and_reflects_at_grazing_angles() {
    let context = super::super::data_layers::fixture::context(true);
    let mut scene = CanvasSceneSnapshot::default();
    let mut ground = CanvasSceneObject::new("sky-receiver", CanvasSceneShape::Cube);
    ground.scale = [80., 1., 80.];
    ground.material.use_inline = true;
    ground.material.inline_surface.roughness = 0.9;
    ground.material.inline_surface.base_color = [0.4, 0.4, 0.4, 1.];
    scene.objects.push(ground);
    let mut atmosphere = CanvasAtmosphere {
        sun_direction_world: [0., 1., 0.],
        cloud_coverage: 0.,
        cloud_density: 1.,
        cloud_thickness_m: 700.,
        ..Default::default()
    };
    scene.environment.atmosphere = Some(atmosphere);
    // 此fixture禁用了空场景默认方向灯。云层自身是唯一随天气改变的入射光源。
    let mut renderer = fixture::renderer(&context, &scene, &Default::default());
    let mut requests = fixture::views();
    for v in &mut requests[..2] {
        let camera = &mut v.view_camera.as_mut().unwrap().camera;
        camera.position = [0., 2.5, 12.];
        camera.target = Some([0., 0., 0.]);
    }
    let read = |r: &mut WgpuCanvasRenderer, label| {
        let capture = fixture::draw(r, &context, &requests, label);
        reference::pixel(&capture.hdr, 24, 16)
    };
    let clear = read(&mut renderer, "sky-irradiance-clear");
    atmosphere.cloud_coverage = 1.;
    scene.environment.atmosphere = Some(atmosphere);
    renderer.set_scene(&scene);
    let cloudy = read(&mut renderer, "sky-irradiance-cloudy");
    assert!(
        cloudy[1] > 1.25 * clear[1] && clear[1] > 0.,
        "过云应增加受光地物的漫射分量 {clear:?} / {cloudy:?}"
    );
    // 黑色非金属消除漫反射。其粗糙度改变后，掠射观察只剩同一片天空的介电反射。
    scene.objects[0].material.inline_surface.base_color = [0., 0., 0., 1.];
    renderer.set_scene(&scene);
    let rough = read(&mut renderer, "sky-reflection-rough");
    scene.objects[0].material.inline_surface.roughness = 0.14;
    renderer.set_scene(&scene);
    let smooth = read(&mut renderer, "sky-reflection-smooth");
    assert!(
        smooth[1] > 1.3 * rough[1] && rough[1] > 0.,
        "光滑地表掠射时应反射更多云光 {rough:?} / {smooth:?}"
    );
}
