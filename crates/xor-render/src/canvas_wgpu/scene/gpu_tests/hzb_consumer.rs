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
        ("lod-clusters", true, true),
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
        if lod && spatial {
            assert!(actual.diagnostics().capabilities.gpu_spatial_visibility);
            assert!(actual.scene.visibility.is_none(), "不得创建第二套索引目录");
        }
        if spatial && !lod {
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
        let native_count = context
            .indexed_indirect_count_support()
            .max_count()
            .is_some();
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

#[test]
#[ignore = "真实 GPU：每段超过旧 96 索引门槛的完整遮挡面，异视图与计数间接绘制"]
fn dense_seed_rejects_hidden_instances_in_only_the_covered_view() {
    let context = super::shared_surface::fixture::context(false);
    let (scene, mut assets) = fixture::input();
    // 与原用例共用遮挡外轮廓，细分成 8 × 8 格，两个物理段各 192 个索引。
    let wall = assets.meshes.iter_mut().find(|m| m.key == "wall").unwrap();
    let vertex = wall.vertices[0];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for y in 0..=8 {
        for x in 0..=8 {
            vertices.push(RenderMeshVertex {
                position: [x as f32 * 0.25 - 1., y as f32 * 0.25 - 1., 0.],
                ..vertex
            });
            if x < 8 && y < 8 {
                let i = y * 9 + x;
                indices.extend([i, i + 1, i + 10, i, i + 10, i + 9]);
            }
        }
    }
    wall.vertices = vertices.into();
    wall.indices = indices.into();
    for (i, part) in wall.submeshes.iter_mut().enumerate() {
        part.index_start = i as u32 * 192;
        part.index_count = 192;
    }
    let views = fixture::views();
    let make = |query| {
        f::renderer(
            &context,
            &scene,
            &assets,
            fixture::config(true, true, query),
            false,
        )
    };
    let mut base = make(false);
    let mut query = make(true);
    let reference = f::draw(&mut base, &context, &views);
    let before = observation::sets(&base, &context, "dense-reference");
    let capture = f::draw(&mut query, &context, &views);
    f::equal("dense-same-pixels", &capture, &reference);
    assert!(query.diagnostics().occlusion_producer.seed_index_work_bound >= 384);
    observation::verify(&query, &base, &context, &before, "dense-query");
}
