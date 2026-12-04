//! 四固定材质族、Blend、Visible/Count/HISM/LOD与真实HDR IBL同一灯目录消费。
use super::*;
pub(super) fn all(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    for (coat, quality) in [
        (false, SpecularAaMode::Disabled),
        (false, SpecularAaMode::GeometricAndTexture),
        (true, SpecularAaMode::Disabled),
        (true, SpecularAaMode::GeometricAndTexture),
    ] {
        let (mut scene, assets) = fixture::data(payload, 1025, coat);
        let mut blend = scene.objects[0].clone();
        blend.id = "e76-real-blend".into();
        blend.position[2] = 0.1;
        blend.material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Blend;
        blend.material.inline_surface.base_color[3] = 0.3;
        scene.objects.push(blend);
        let mut hidden = scene.objects[0].clone();
        hidden.id = "e76-hism-hidden".into();
        hidden.position[0] = 10000.;
        scene.objects.push(hidden);
        let requests = fixture::requests(&scene);
        for route in [0, 1, 2] {
            let samples = if route == 2 {
                SceneMsaaMode::Msaa4x
            } else {
                SceneMsaaMode::Disabled
            };
            let mut reference = fixture::renderer(
                context,
                &scene,
                &assets,
                quality,
                route,
                samples,
                fixture::baseline_limit(1025, 1),
            );
            let mut directory = fixture::renderer(
                context,
                &scene,
                &assets,
                quality,
                route,
                samples,
                64 * 1024 * 1024,
            );
            let label = format!("e76-coat{coat}-{quality:?}-route{route}");
            let expected = capture::encode(&mut reference, context, &requests)
                .submit(context, &(label.clone() + "-old"));
            let actual =
                capture::encode(&mut directory, context, &requests).submit(context, &label);
            assert_eq!(actual, expected);
            inspection::graph(&directory, true);
            inspection::inspect(&directory, context);
            assert_eq!(directory.diagnostics().local_lighting.directory_views, 1);
            assert!(!directory.scene.mesh.transparent.is_empty());
            if route == 2 {
                let visibility = directory.scene.visibility.as_ref().unwrap();
                let (buffer, offset, bytes) = visibility.test_spatial_stats(0);
                let stats = super::super::visibility::read_buffer(
                    context.device(),
                    context.queue(),
                    buffer,
                    offset,
                    bytes,
                );
                assert!(
                    stats.iter().any(|&word| word > 0),
                    "真实HISM traversal必须执行"
                );
            }
            if route > 0 {
                assert!(
                    directory
                        .diagnostics()
                        .work
                        .multi_draw_indexed_indirect_count_calls
                        > 0,
                    "两真实primitive必须实际Count消费"
                );
            }
        }
    }
    multiview(context, payload);
    lod(context);
    ibl(context, payload);
}
fn multiview(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (mut scene, assets) = fixture::data(payload, 1025, false);
    // 每个球跨过所有深度层与XY，证明实际FS Dense完整回退仍严格同图。
    for light in &mut scene.lights {
        light.range = 200000.;
    }
    let mut requests = fixture::requests(&scene);
    requests[0].rect = PhysicalCanvasRect::new(0, 0, 32, 64);
    let mut second = requests[0].clone();
    second.id = "e76-other-logical-camera".into();
    second.rect = PhysicalCanvasRect::new(32, 0, 80, 64);
    second.view_camera.as_mut().unwrap().camera.projection = CanvasProjection::Orthographic {
        vertical_size: 2.4,
        near: 0.5,
        far: 25.,
    };
    requests.push(second);
    let mut old = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        0,
        SceneMsaaMode::Disabled,
        fixture::baseline_limit(1025, 2),
    );
    let mut new = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        0,
        SceneMsaaMode::Disabled,
        64 * 1024 * 1024,
    );
    let reference =
        capture::encode(&mut old, context, &requests).submit(context, "e76-two-cameras-dense-old");
    let actual = capture::encode(&mut new, context, &requests)
        .submit(context, "e76-two-cameras-dense-directory");
    assert_eq!(actual, reference);
    assert_eq!(new.diagnostics().local_lighting.directory_views, 2);
    let views = &new.scene.local_lighting.views;
    assert!(!views[0].mask_lease().same_allocation(views[1].mask_lease()));
    assert!(!views[0].directory.as_ref().unwrap().leases[1]
        .same_allocation(&views[1].directory.as_ref().unwrap().leases[1]));
    assert!(
        inspection::inspect(&new, context)[0] > 0,
        "真实全覆盖灯集合必须Dense"
    );
}
fn lod(context: &Arc<GpuContext>) {
    let (mut scene, assets) = super::super::shared_surface::fixture::scene_assets();
    scene.lights = super::super::local_lighting_depth::support::fixture(1025, false)
        .0
        .lights;
    let requests = fixture::requests(&scene);
    let mut baseline = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        3,
        SceneMsaaMode::Disabled,
        fixture::baseline_limit(1025, 1),
    );
    let mut directory = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        3,
        SceneMsaaMode::Disabled,
        64 * 1024 * 1024,
    );
    let reference =
        capture::encode(&mut baseline, context, &requests).submit(context, "e76-lod-old");
    let actual =
        capture::encode(&mut directory, context, &requests).submit(context, "e76-lod-directory");
    assert_eq!(actual, reference);
    assert!(directory
        .scene
        .graph
        .passes()
        .contains(&ProductionPass::GpuMeshLod));
    assert!(
        directory.diagnostics().work.indirect_indexed_draw_calls
            + directory
                .diagnostics()
                .work
                .multi_draw_indexed_indirect_count_calls
            > 0
    );
}
fn ibl(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (mut scene, mut assets) = fixture::data(payload, 1025, true);
    let environment = xor_asset::importers::environment::EnvironmentPayload::from_rgba32f(
        8,
        4,
        vec![[1., 0.5, 0.25, 1.]; 32].into(),
        Default::default(),
    )
    .unwrap();
    let asset = crate::production::RenderEnvironmentAsset::from_payload(
        "e76-ready-hdr",
        "目录HDR",
        1,
        environment,
    )
    .unwrap();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(asset.asset_key().clone());
    assets.environments.push(asset);
    let requests = fixture::requests(&scene);
    let mut captures = Vec::new();
    for budget in [fixture::baseline_limit(1025, 1), 64 * 1024 * 1024] {
        let mut renderer = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::GeometricAndTexture,
            0,
            SceneMsaaMode::Disabled,
            budget,
        );
        let mut last = None;
        for attempt in 0..8 {
            last = Some(
                capture::encode(&mut renderer, context, &requests)
                    .submit(context, &format!("e76-ibl-{budget}-{attempt}")),
            );
            if renderer.diagnostics().environment.ready {
                break;
            }
        }
        assert!(renderer.diagnostics().environment.ready);
        captures.push(last.unwrap());
    }
    assert_eq!(captures[0], captures[1]);
}
