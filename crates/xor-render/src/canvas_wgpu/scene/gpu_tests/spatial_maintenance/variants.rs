//! 原M2/LOD资格和独立caster仍消费同代来源；不把这些目录叫HLOD。
use super::*;
pub(super) fn verify(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
) {
    for (name, lod, m2) in [("m2", false, true), ("lod", true, false)] {
        let config = ProductionRendererConfig {
            gpu_mesh_lod: lod,
            gpu_spatial_visibility: !lod,
            gpu_occlusion_producer: m2,
            gpu_occlusion_culling: m2,
            ..fixture::config(true)
        };
        let mut a = f::renderer(context, scene, assets, config, false);
        let mut b = f::renderer(
            context,
            scene,
            assets,
            ProductionRendererConfig {
                spatial_maintenance: SpatialMaintenanceMode::RefitOnly,
                ..config
            },
            false,
        );
        f::draw(&mut a, context, views);
        f::draw(&mut b, context, views);
        let ai = f::draw(&mut a, context, views);
        let bi = f::draw(&mut b, context, views);
        f::equal(&format!("e89-{name}-same-source"), &ai, &bi);
        observation::same_sets(&a, &b, context, &format!("e89-{name}-sets"));
        if m2 {
            assert!(a.diagnostics().occlusion_producer.query_enabled);
            observation::coarse(&a, context, "e89-m2-coarse");
        } else {
            assert!(a.scene.lod_active_views[..2].iter().all(|v| *v));
            assert!(a.scene.test_spatial_frame_owner().is_none());
        }
    }
    let mut lit = scene.clone();
    lit.objects[1].shadow_caster_policy =
        crate::canvas_scene::CanvasShadowCasterPolicy::IgnoreCameraLayers;
    let mut sun = crate::canvas_scene::CanvasSceneLight::new(
        "e89-sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    sun.direction = [-0.4, -0.5, -1.];
    lit.lights.push(sun);
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Low,
        ..fixture::config(true)
    };
    let mut a = f::renderer(context, &lit, assets, config, false);
    let mut b = f::renderer(
        context,
        &lit,
        assets,
        ProductionRendererConfig {
            spatial_maintenance: SpatialMaintenanceMode::RefitOnly,
            ..config
        },
        false,
    );
    for r in [&mut a, &mut b] {
        f::draw(r, context, views);
        f::draw(r, context, views);
    }
    assert!(a.scene.shadow_casters_active && b.scene.shadow_casters_active);
    let read = |r: &WgpuCanvasRenderer| {
        let (args, _, _, _) = r.scene.shadow_casters.as_ref().unwrap().test_outputs();
        observation::words(context, args)
    };
    assert_eq!(read(&a), read(&b), "camera root目录不能过滤独立caster");
}
