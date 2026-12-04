//! 原精准工具/公开ID/来源恢复与独立Shadow，不把代理图像当精确ID。
use super::*;
pub(super) fn precise_and_source(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
) {
    let mut actual = f::renderer(context, scene, assets, config, false);
    for (name, profile) in [
        ("scene3d", RenderCanvasProfile::Scene3D),
        ("cad", RenderCanvasProfile::Cad),
    ] {
        let mut exact = views.to_vec();
        exact[0].profile = profile;
        let expected = fixture::reference(context, scene, assets, config, &exact, false);
        let image = f::draw(&mut actual, context, &exact);
        f::equal(&format!("e92-precise-{name}"), &image, &expected);
        assert_eq!(actual.diagnostics().hlod.proxy_view_cut_count, 0);
    }
    let mut id_views = views.to_vec();
    id_views[0].auxiliary_outputs = CanvasAuxiliaryOutputs {
        depth: true,
        normal_roughness: true,
        object_id: true,
        motion_vectors: false,
    };
    let encoded =
        super::super::shared_surface::encode(&mut actual, context, f::EXTENT, &id_views).unwrap();
    let (image, copies, hits) =
        super::super::shared_surface::submit(encoded, context, "e92-public-precise-id");
    let expected = fixture::reference(context, scene, assets, config, &id_views, false);
    assert_eq!(image, expected.output);
    assert_eq!(copies.len(), 1);
    assert_eq!(hits.len(), 2);
    let ids = hits
        .into_iter()
        .map(|h| h.object_id.unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        ids,
        BTreeSet::from(["fine-left".to_owned(), "fine-right".to_owned()])
    );
    assert_eq!(actual.diagnostics().hlod.proxy_view_cut_count, 0);
    for (name, change) in [("selected", 0), ("trs-stale", 1), ("missing-proof", 2)] {
        let mut changed = scene.clone();
        match change {
            0 => changed.objects[1].selected = true,
            1 => changed.objects[1].position[0] += 0.05,
            _ => changed.hlod_groups[0].source_proof = None,
        }
        actual.set_scene(&changed);
        let image = f::draw(&mut actual, context, views);
        let expected = fixture::reference(context, &changed, assets, config, views, false);
        f::equal(&format!("e92-{name}-conservative-fine"), &image, &expected);
        observation::sets(&actual, context, &format!("e92-{name}"), false);
        actual.set_scene(scene);
        let restored = f::draw(&mut actual, context, views);
        let expected = fixture::reference(context, scene, assets, config, views, true);
        f::equal(
            &format!("e92-{name}-same-source-restored"),
            &restored,
            &expected,
        );
        observation::sets(&actual, context, &format!("e92-{name}-restored"), true);
    }
    // 换版真实内容只走原资产移交，不能因key/revision未变复用旧proof。
    let mut changed_assets = assets.clone();
    Arc::make_mut(&mut changed_assets.meshes[0].vertices)[0].normal = [0., 1., 0.];
    actual.set_assets(&changed_assets);
    let image = f::draw(&mut actual, context, views);
    let expected = fixture::reference(context, scene, &changed_assets, config, views, false);
    f::equal("e92-real-asset-content-stale", &image, &expected);
    observation::sets(&actual, context, "e92-real-asset-stale-sets", false);
    actual.set_assets(assets);
    let image = f::draw(&mut actual, context, views);
    let expected = fixture::reference(context, scene, assets, config, views, true);
    f::equal("e92-real-asset-content-restored", &image, &expected);
    observation::sets(&actual, context, "e92-real-asset-restored-sets", true);
}
pub(super) fn shadow(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
) {
    let mut lit = scene.clone();
    // 单层Shadow默认可能用Direct，明确原IgnoreCameraLayers政策才取得独立caster。
    lit.objects[1].shadow_caster_policy =
        crate::canvas_scene::CanvasShadowCasterPolicy::IgnoreCameraLayers;
    lit.hlod_groups[0].source_proof =
        Some(capture_hlod_source_proof(&lit, assets, "proxy").unwrap());
    let mut sun = crate::canvas_scene::CanvasSceneLight::new(
        "e92-sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    sun.direction = [-0.4, -0.5, -1.];
    lit.lights.push(sun);
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Low,
        ..config
    };
    let mut actual = f::renderer(context, &lit, assets, config, false);
    f::draw(&mut actual, context, views);
    let a = observation::caster(&actual, context, "e92-caster-proxy-view");
    let mut near = views.to_vec();
    near[0].profile = RenderCanvasProfile::Scene3D;
    f::draw(&mut actual, context, &near);
    let b = observation::caster(&actual, context, "e92-caster-fine-view");
    assert_eq!(a, b, "精准caster不能随同camera cut变化");
}
