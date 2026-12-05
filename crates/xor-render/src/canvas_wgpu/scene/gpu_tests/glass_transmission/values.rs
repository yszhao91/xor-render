//! 独立Beer黄金及原背景实际同帧参考，不以IBL或清屏色代替透射。
use super::*;
pub(super) fn optical(context: &Arc<GpuContext>) {
    let (scene, assets) = fixture::data();
    let request = fixture::request();
    let config = fixture::config(SceneMsaaMode::Disabled, SpecularAaMode::Disabled);
    let mut background = scene.clone();
    background.objects.remove(0);
    let mut r = fixture::renderer(context, &background, &assets, config);
    let expected = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-real-opaque-background",
    );
    let mut r = fixture::renderer(context, &scene, &assets, config);
    let thin = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-ior1-thin-transmission",
    );
    assert_eq!(
        capture::center(&thin.hdr),
        capture::center(&expected.hdr),
        "IOR1薄面真实读取opaque背景"
    );
    let center = (EXTENT[1] / 2 * EXTENT[0] + EXTENT[0] / 2) as usize;
    assert!(u32::from_le_bytes(thin.id[center * 4..center * 4 + 4].try_into().unwrap()) > 0);
    let n = capture::center(&thin.normal);
    assert!(n[2] > 0.99 && n[3] > 0.);
    assert_eq!(r.scene.mesh.glass.len(), 1);
    // 实际22纹理设备用FullBindings；禁HDR生成不切旧LegacyModes双四变体。
    assert_eq!(
        r.scene.pipelines.environment_flavor,
        crate::canvas_wgpu::scene::environment::EnvironmentPipelineFlavor::FullBindings
    );
    assert_eq!(r.scene.pipelines.glass_pipeline_count(), 4);
    assert!(r
        .diagnostics()
        .passes
        .contains(&ProductionPass::GlassForward));
    let mut numeric = scene.clone();
    numeric.objects[0].material.inline_surface.volume = Some(xor_asset::VolumeParameters {
        thickness: 0.5,
        attenuation_distance: xor_asset::VolumeAttenuationDistance::Finite(1.),
        attenuation_color: [0.25, 0.5, 1.],
    });
    r.set_scene(&numeric);
    let numeric = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-volume-numeric-only-future-parameters",
    );
    let numeric_expected = capture::center(&expected.hdr)[0] * 0.25_f64.powf(0.5);
    let bound =
        numeric_expected.abs() * 2_f64.powi(-10) + 64. * f64::from(f32::EPSILON) + 2_f64.powi(-24);
    assert!(
        (capture::center(&numeric.hdr)[0] - numeric_expected).abs() <= bound,
        "纯Volume数值Delta必须用未来参数建真实metric，不能复用薄面flag0"
    );
    let mut volume = scene.clone();
    volume.objects[0].scale[2] = 0.5;
    volume.objects[0].material.inline_surface.volume = Some(xor_asset::VolumeParameters {
        thickness: 0.5,
        attenuation_distance: xor_asset::VolumeAttenuationDistance::Finite(1.),
        attenuation_color: [0.25, 0.5, 1.],
    });
    let mut baked = assets.clone();
    for s in &mut baked
        .meshes
        .iter_mut()
        .find(|m| m.key == "fine")
        .unwrap()
        .submeshes
    {
        s.volume_transform = Some(xor_asset::ModelVolumeTransform {
            baked_from_mesh: [[1., 0., 0.], [0., 1., 0.], [0., 0., 3.]],
        });
    }
    r.set_assets(&baked);
    r.set_scene(&volume);
    let beer = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-source3-instance-half-beer",
    );
    let base = capture::center(&expected.hdr);
    let actual = capture::center(&beer.hdr);
    // 世界d=-Z，Azz3×Bzz.5=1.5；独立f64路径=.5×1.5=.75。
    for (channel, color) in [0.25_f64, 0.5, 1.].into_iter().enumerate() {
        let value = base[channel] * color.powf(0.75);
        // 实际背景已half；一次输出half量化+保守f32 log/exp界，不能容纳错误identity厚度。
        let bound = value.abs() * 2_f64.powi(-10) + 64. * f64::from(f32::EPSILON) + 2_f64.powi(-24);
        assert!(
            (actual[channel] - value).abs() <= bound,
            "Beer通道{channel}: {actual:?}, expected={value}, bound={bound}"
        );
    }
    let mut sampled = volume.clone();
    let mut data = baked.clone();
    data.textures
        .push(fixture::texture("e78-rg", [255, 128, 0, 255]));
    sampled.objects[0].material.inline_textures.volume = Some(xor_asset::MaterialVolumeTextures {
        thickness: Some("e78-rg".into()),
        ..Default::default()
    });
    r.set_assets(&data);
    r.set_scene(&sampled);
    let sampled = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-real-thickness-green",
    );
    assert!(capture::center(&sampled.hdr)[0] > actual[0]);
    let mut zero = scene.clone();
    zero.objects[0]
        .material
        .inline_surface
        .transmission
        .as_mut()
        .unwrap()
        .factor = 0.;
    r.set_assets(&assets);
    r.set_scene(&zero);
    let off = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-factor0-author-preserved",
    );
    let mut absent = zero.clone();
    absent.objects[0].material.inline_surface.transmission = None;
    r.set_scene(&absent);
    let absent = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-absent-transmission",
    );
    capture::equal(&off, &absent);
    let mut mixed = scene.clone();
    let mut inactive = mixed.objects[0].clone();
    inactive.id = "e78-inert-mixed-row".into();
    inactive.position[2] = -0.25;
    inactive
        .material
        .inline_surface
        .transmission
        .as_mut()
        .unwrap()
        .factor = 0.;
    inactive.material.inline_surface.emissive_color = [0.5, 0.125, 0.25];
    inactive.material.inline_surface.emissive_strength = 1.;
    mixed.objects.push(inactive);
    r.set_scene(&mixed);
    let actual = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-mixed-storage-opaque-row",
    );
    assert_eq!(r.scene.mesh.glass.len(), 1, "混批0标量不能变为玻璃subset");
    mixed.objects.remove(0);
    let mut reference = fixture::renderer(context, &mixed, &assets, config);
    let expected = capture::draw(
        &mut reference,
        context,
        std::slice::from_ref(&request),
        "e78-mixed-row-opaque-reference",
    );
    assert_eq!(capture::center(&actual.hdr), capture::center(&expected.hdr));
}
pub(super) fn families(context: &Arc<GpuContext>) {
    super::families::check(context);
}
pub(super) fn multiview_and_attributes(context: &Arc<GpuContext>) {
    super::views::check(context);
}
