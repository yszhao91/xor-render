//! named值当前只改变光学输出；同revision资产发布仍须让真实方向缓存重新绘制。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
use crate::canvas_wgpu::scene::gpu_tests::cascaded_shadows::observation;

fn renderer(context: &Arc<xor_gpu::GpuContext>, f: &fixture::Fixture) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Low,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut r = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    r.set_display_style(CanvasDisplayStyle::Shaded);
    r.set_gizmo_mode(CanvasGizmoMode::Hidden);
    r.set_assets(&f.assets);
    r.set_scene(&f.actual);
    r
}

fn shadow(r: &WgpuCanvasRenderer, ctx: &Arc<xor_gpu::GpuContext>, label: &str) -> Vec<u32> {
    let layer = r
        .scene
        .shadow_families
        .families()
        .next()
        .unwrap()
        .layers()
        .next()
        .unwrap();
    observation::depth(r, ctx, layer.key(), label, true)
}

#[test]
#[ignore = "真实GPU：同revision父/实例named改值使暖方向阴影缓存失效，真实atlas与冷新Renderer一致"]
fn typed_python_gpu_named_values_without_revision_bump_invalidate_static_shadow() {
    let context = base::context(false);
    for scope in [Scope::Material, Scope::Instance] {
        let mut f = source(scope);
        let original_revisions = revisions(&f);
        for object in &mut f.actual.objects {
            object.cast_shadows = true;
        }
        let mut sun = CanvasSceneLight::new("same-revision-sun", CanvasLightKind::Directional);
        sun.direction = [0., 0., -1.];
        sun.intensity = 2.;
        f.actual.lights = vec![sun];
        let label = format!("named-same-revision-cache-{scope:?}");
        let mut r = renderer(&context, &f);
        let owner = r.scene.shadow_cache_owner();
        for stage in ["cold", "warm", "hit"] {
            super::super::super::fixture::draw(
                &mut r,
                &context,
                &f.actual,
                &format!("{label}-{stage}"),
            );
        }
        let old = owner.snapshot();
        assert_eq!(old.0.len(), 1);
        assert_eq!(old.2.hits, 1, "真实共同帧先建立暖缓存命中");
        let before_depth = shadow(&r, &context, &format!("{label}-before-shadow"));
        let sequence = old.1.unwrap();

        change(&mut f, scope, 1., 1.3125);
        assert_eq!(revisions(&f), original_revisions);
        assert!(r.set_assets(&f.assets), "仅named变化仍须发布原资产更新");
        let changed = super::super::super::fixture::draw(
            &mut r,
            &context,
            &f.actual,
            &format!("{label}-changed"),
        );
        let after = owner.snapshot();
        assert_eq!(after.0.len(), 1);
        assert_eq!(after.2.hits, 0);
        assert_eq!(after.2.misses, 1, "同修订named变化后不能继续用旧签名");
        assert!(after.1.unwrap() > sequence);
        assert_eq!(after.0[0].scene_revision, old.0[0].scene_revision);
        assert!(after.0[0].asset_revision > old.0[0].asset_revision);
        let after_depth = shadow(&r, &context, &format!("{label}-after-shadow"));
        assert_eq!(
            before_depth, after_depth,
            "当前作者仅光学输出，遮挡几何不变"
        );
        let mut cold = renderer(&context, &f);
        let expected = super::super::super::fixture::draw(
            &mut cold,
            &context,
            &f.actual,
            &format!("{label}-fresh-reference"),
        );
        capture::equal_surface(&changed, &expected);
        assert_eq!(
            after_depth,
            shadow(&cold, &context, &format!("{label}-fresh-shadow")),
            "同输入的重新绘制与新Renderer实际atlas相同",
        );
        let stable = super::super::super::fixture::draw(
            &mut r,
            &context,
            &f.actual,
            &format!("{label}-stable"),
        );
        capture::equal_surface(&stable, &expected);
        assert_eq!(owner.snapshot().2.hits, 1);
        fact(
            &format!("{label}-facts"),
            serde_json::json!({
                "scope":format!("{scope:?}"),"revision":original_revisions,
                "old_sequence":sequence,"changed_sequence":after.1,
                "asset_revision_before":old.0[0].asset_revision,
                "asset_revision_after":after.0[0].asset_revision,
                "cache_miss_after_named_update":after.2.misses,
                "stable_cache_hits":owner.snapshot().2.hits,
                "shadow_depth_observation":"实际atlas 97x65 min观测，非完整分辨率画质验收",
                "coverage_contract":"现有作者只改emissive，未接作者Mask",
            }),
        );
    }
}
