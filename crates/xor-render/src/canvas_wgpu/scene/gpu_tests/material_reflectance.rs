//! 真实主图验证反射率边界：实例Tint乘积受限，Unlit与发光仍保留HDR。
use super::{material_samplers::fixture as f, *};
use std::sync::Arc;

#[test]
#[ignore = "实际GPU：PBR反射率边界与Unlit/Emissive HDR的独立栅格参考"]
fn production_reflectance_bounds_tint_without_clamping_hdr_radiance() {
    let context = super::scene_msaa::fixture::context();
    let (mut scene, mut assets) = f::data();
    let lights = scene.lights.clone();
    let object = &mut scene.objects[0];
    object.material.inline_textures = Default::default();
    object.material.inline_surface = Default::default();
    object.material.inline_surface.base_color = [4., 2., 0.5, 1.];
    let mut bounded = scene.clone();
    bounded.objects[0].material.inline_surface.base_color = [1., 1., 0.5, 1.];
    // 独立受限作者输入在同生产管线比较；绝对BRDF另由独立f64方程验证。
    let mut actual = f::renderer(&context, &scene, &assets);
    let mut reference = f::renderer(&context, &bounded, &assets);
    f::equal(
        "e64-pbr-reflectance",
        &f::draw(&mut actual, &context, &scene),
        &f::draw(&mut reference, &context, &bounded),
    );

    scene.objects[0].material.inline_surface.unlit = true;
    bounded.objects[0].material.inline_surface.unlit = true;
    let mut actual = f::renderer(&context, &scene, &assets);
    let mut reference = f::renderer(&context, &bounded, &assets);
    let high = f::draw(&mut actual, &context, &scene);
    let low = f::draw(&mut reference, &context, &bounded);
    f::save("e64-unlit-hdr", &high);
    assert_ne!(high.hdr, low.hdr, "Unlit颜色不是物理反射率");
    assert!(has_hdr_radiance(&high.hdr), "Unlit保留大于1的HDR颜色");

    scene.objects[0].material.inline_surface.base_color = [1.; 4];
    bounded.objects[0].material.inline_surface.base_color = [1.; 4];
    for source in [&mut scene, &mut bounded] {
        source.lights.clear();
        source.environment.mode = crate::canvas_scene::EnvironmentMode::Disabled;
        source.objects[0].material.inline_surface.unlit = false;
        source.objects[0].material.inline_surface.emissive_color = [2., 0.5, 0.25];
    }
    scene.objects[0].material.inline_surface.emissive_strength = 8.;
    bounded.objects[0].material.inline_surface.emissive_strength = 1.;
    let mut actual = f::renderer(&context, &scene, &assets);
    let mut reference = f::renderer(&context, &bounded, &assets);
    let high = f::draw(&mut actual, &context, &scene);
    let low = f::draw(&mut reference, &context, &bounded);
    f::save("e64-emissive-hdr", &high);
    assert_ne!(high.hdr, low.hdr, "发光强度不受反射率上限约束");
    assert!(has_hdr_radiance(&high.hdr), "发光保留大于1的HDR能量");
    let center = (32 * 64 + 32) * 8;
    assert_eq!(
        &high.hdr[center..center + 6],
        &[0x00, 0x34, 0x00, 0x2c, 0x00, 0x28],
        "无灯无环境的实际发光[16,4,2]/64，不能截到反射率1"
    );

    // 真实编辑器选择Tint为(.35,1.25,2)，两侧保持同一选择轮廓。
    for source in [&mut scene, &mut bounded] {
        source.lights.clone_from(&lights);
        source.environment.mode = crate::canvas_scene::EnvironmentMode::Preview;
        source.objects[0].selected = true;
        source.objects[0].material.inline_surface.emissive_strength = 0.;
    }
    bounded.objects[0].material.inline_surface.base_color = [1., 0.8, 0.5, 1.];
    let mut actual = f::renderer(&context, &scene, &assets);
    let mut reference = f::renderer(&context, &bounded, &assets);
    f::equal(
        "e64-selected-tint-reflectance",
        &draw_scene(&mut actual, &context, &scene),
        &draw_scene(&mut reference, &context, &bounded),
    );
    // MAX作者值与零纹理通道仍必须为零；实际选择Tint不能产生Inf×0。
    scene.objects[0].material.inline_surface.base_color = [1., 1., f32::MAX, 1.];
    bounded.objects[0].material.inline_surface.base_color = [1.; 4];
    for source in [&mut scene, &mut bounded] {
        source.objects[0].material.inline_textures.base_color = Some("slot0".into());
    }
    assets.textures[0].mips.truncate(1);
    assets.textures[0].mips[0].rgba8 = [255, 128, 0, 255].repeat(32 * 32).into();
    let mut actual = f::renderer(&context, &scene, &assets);
    let mut reference = f::renderer(&context, &bounded, &assets);
    f::equal(
        "e64-zero-channel-max-author",
        &draw_scene(&mut actual, &context, &scene),
        &draw_scene(&mut reference, &context, &bounded),
    );
}

fn draw_scene(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
) -> f::Capture {
    let request = crate::canvas::RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "e64-reflectance-scene".into(),
        rect: crate::canvas::PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: crate::canvas::RenderCanvasProfile::Scene3D,
        clear_color: [0., 0., 0., 1.],
        view_camera: scene.camera.map(|camera| crate::canvas::RenderViewCamera {
            camera,
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    };
    super::scene_msaa::fixture::encode(renderer, context, [64, 64], &[request], 1, true, true)
        .unwrap()
        .submit(context)
}

fn has_hdr_radiance(bytes: &[u8]) -> bool {
    // 已冻结HDR存储合同为1/64；半精度0x2400对应场景线性亮度1。
    bytes.as_chunks::<8>().0.iter().any(|pixel| {
        pixel[..6].as_chunks::<2>().0.iter().any(|channel| {
            let bits = u16::from_le_bytes(*channel);
            bits & 0x8000 == 0 && bits > 0x2400 && bits < 0x7c00
        })
    })
}
