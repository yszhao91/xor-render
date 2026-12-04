//! 当前帧真实M1→M2→Flat/HISM/LOD与Count；默认关闭和资源生命周期同一综合。
use super::draw_count::fixture as f;
use super::*;
use crate::{
    canvas::RenderViewCamera,
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera, EnvironmentMode},
    production::{RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, RenderSubmesh},
};
use std::{collections::BTreeSet, sync::Arc};
mod fixture;
mod lifecycle;
mod observation;
mod variants;
#[test]
#[ignore = "真实GPU：同帧HZB三route消费、独立view/Shadow、近面与形变保守、取消/预算/最后owner"]
fn e85_current_hzb_gpu_queries_feed_indirect_routes_and_keep_conservative_owners() {
    let context = super::shared_surface::fixture::context(false);
    let (scene, assets) = fixture::input();
    let views = fixture::views();
    for (name, lod, spatial) in [
        ("flat", false, false),
        ("hism", false, true),
        ("lod", true, false),
    ] {
        let config = fixture::config(lod, spatial, true);
        let mut actual = f::renderer(&context, &scene, &assets, config, false);
        let mut baseline = f::renderer(
            &context,
            &scene,
            &assets,
            fixture::config(lod, spatial, false),
            false,
        );
        let reference = f::draw(&mut baseline, &context, &views);
        let before = observation::sets(&baseline, &context, &format!("e85-{name}-baseline"));
        let capture = f::draw(&mut actual, &context, &views);
        f::equal(&format!("e85-{name}-query-image"), &capture, &reference);
        observation::verify(
            &actual,
            &baseline,
            &context,
            &before,
            &format!("e85-{name}-query"),
        );
        if spatial {
            assert!(actual
                .scene
                .visibility
                .as_ref()
                .unwrap()
                .scene
                .as_ref()
                .unwrap()
                .hierarchy
                .is_some());
        }
        if lod {
            assert!(actual.scene.lod_active_views[..2].iter().all(|v| *v));
        }
        let runs = if lod {
            &actual.scene.mesh.indirect_runs.lod.surface
        } else {
            &actual.scene.mesh.indirect_runs.visible.surface
        };
        assert!(
            runs.iter().any(|r| r.bins.end - r.bins.start >= 2),
            "真实同page同绑定的wall两三角必须满足原Count资格"
        );
        let native_count = context.indexed_indirect_count_support().max_count().is_some();
        assert_eq!(actual.scene.draw_count_active_views[..2], [native_count; 2]);
        super::draw_count::route::verify(&context, &actual, &[ProductionPass::HdrForward]);
        if name == "flat" {
            lifecycle::verify(&mut actual, &mut baseline, &context, &views);
            variants::mask_and_shadow(&context, &scene, &assets, &views);
            variants::unsupported(&context, &scene, &assets, &views);
            lifecycle::budget(&context, &scene, &assets, &views);
        }
    }
}
