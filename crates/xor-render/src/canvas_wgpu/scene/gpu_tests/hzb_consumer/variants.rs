//! Mask不进入opaque种子；独立Shadow与不支持的实际Device/MSAA沿原路径。
use super::*;
pub(super) fn mask_and_shadow(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
) {
    let mut mask = scene.clone();
    let wall = mask.objects.iter_mut().find(|o| o.id == "wall").unwrap();
    wall.material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    wall.material.inline_surface.base_color[3] = 0.;
    let mut a = f::renderer(
        context,
        &mask,
        assets,
        fixture::config(false, false, true),
        false,
    );
    let mut b = f::renderer(
        context,
        &mask,
        assets,
        fixture::config(false, false, false),
        false,
    );
    let ai = f::draw(&mut a, context, views);
    let bi = f::draw(&mut b, context, views);
    f::equal("e85-mask-empty-seed", &ai, &bi);
    let sets = observation::sets(&a, context, "e85-mask-visible");
    assert!(sets[0].contains("hidden"));
    // 独立caster的GpuVisibility没有query bindgroup，主图隐藏源依然可投影。
    let mut lit = scene.clone();
    // 原默认CameraVisible+单层Shadow合法走Direct；显式政策才建立独立GPU caster。
    // 不改Main层/可见性，M2隐藏的源仍保留在投影集合。
    lit.objects
        .iter_mut()
        .find(|o| o.id == "hidden")
        .unwrap()
        .shadow_caster_policy = crate::canvas_scene::CanvasShadowCasterPolicy::IgnoreCameraLayers;
    let mut sun = crate::canvas_scene::CanvasSceneLight::new(
        "e85-sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    sun.direction = [-0.4, -0.5, -1.];
    lit.lights.push(sun);
    let mut a = f::renderer(
        context,
        &lit,
        assets,
        ProductionRendererConfig {
            shadow_quality: ShadowQuality::Low,
            ..fixture::config(false, false, true)
        },
        false,
    );
    let mut b = f::renderer(
        context,
        &lit,
        assets,
        ProductionRendererConfig {
            shadow_quality: ShadowQuality::Low,
            ..fixture::config(false, false, false)
        },
        false,
    );
    f::draw(&mut a, context, views);
    f::draw(&mut b, context, views);
    for r in [&a, &b] {
        assert!(r.scene.mesh.shadow_caster_opt_in_count > 0);
        assert!(r.scene.shadow_casters_active);
        assert!(r
            .diagnostics()
            .passes
            .contains(&ProductionPass::ShadowCasterSelection));
    }
    let read = |r: &WgpuCanvasRenderer, label: &str| {
        let (args, _, _, _) = r.scene.shadow_casters.as_ref().unwrap().test_outputs();
        observation::words(context, args, label)
    };
    assert_eq!(
        read(&a, "e85-shadow-query"),
        read(&b, "e85-shadow-baseline")
    );
    let depth = super::super::geometry_paging::shadow_probe::read_family_with_coverage;
    assert_eq!(
        depth(&a, context, 0, "e85-query-shadow-depth", true),
        depth(&b, context, 0, "e85-baseline-shadow-depth", true)
    );
}
pub(super) fn unsupported(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
) {
    let mode = crate::production::SceneMsaaMode::Msaa4x;
    let mut a = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            scene_msaa: mode,
            ..fixture::config(false, false, true)
        },
        false,
    );
    let mut b = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            scene_msaa: mode,
            ..fixture::config(false, false, false)
        },
        false,
    );
    let ai = f::draw(&mut a, context, views);
    let bi = f::draw(&mut b, context, views);
    f::equal("e85-msaa-conservative-fallback", &ai, &bi);
    assert!(!a.diagnostics().occlusion_producer.query_enabled);
    assert!(a
        .diagnostics()
        .occlusion_producer
        .unsupported_reason
        .as_ref()
        .unwrap()
        .contains("MSAA"));
    assert!(a.scene.occlusion_consumer.program.is_none());
    let weak = super::super::shared_surface::fixture::context(true);
    // 该Device只允许4个Storage，不能承载真实动态Compute所需的6个绑定。
    // 弱设备检查借同rest几何的合法静态来源；强设备分支仍保留未知动态源。
    let mut static_assets = assets.clone();
    for mesh in &mut static_assets.meshes {
        mesh.animation = None;
    }
    let mut a = f::renderer(
        &weak,
        scene,
        &static_assets,
        fixture::config(false, false, true),
        true,
    );
    let mut b = f::renderer(
        &weak,
        scene,
        &static_assets,
        fixture::config(false, false, false),
        true,
    );
    let ai = f::draw(&mut a, &weak, views);
    let bi = f::draw(&mut b, &weak, views);
    f::equal("e85-weak-acquired-conservative", &ai, &bi);
    assert!(!a.diagnostics().occlusion_producer.query_enabled);
    assert!(a
        .diagnostics()
        .occlusion_producer
        .unsupported_reason
        .is_some());
    assert!(a.scene.occlusion_consumer.program.is_none());
    assert_eq!(a.scene.occlusion.test_budget().used_bytes(), 0);
}
