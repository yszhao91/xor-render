//! 真HISM/Main消费者、分批拓扑替换及同预算寿命；性能保持未测。
use super::draw_count::fixture as f;
use super::*;
use crate::{
    canvas::RenderViewCamera,
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera, EnvironmentMode},
    production::{RenderAssetSnapshot, SpatialMaintenanceMode, SpatialMaintenanceSettings},
};
use std::{collections::BTreeSet, sync::Arc};
mod budget;
mod fixture;
mod lifecycle;
mod observation;
mod rebuild;
mod variants;

#[test]
#[ignore = "真实GPU：有界HISM重整/当前root粗筛、独立frame目录、间接Count/M2/Shadow、取消和实际退款"]
fn e89_incremental_hism_and_cpu_roots_keep_actual_indirect_images_and_owners() {
    let context = super::shared_surface::fixture::context(false);
    let (scene, assets) = fixture::input();
    let views = fixture::views();
    let mut actual = f::renderer(&context, &scene, &assets, fixture::config(true), false);
    let mut baseline = f::renderer(&context, &scene, &assets, fixture::config(false), false);
    let a = f::draw(&mut actual, &context, &views);
    let b = f::draw(&mut baseline, &context, &views);
    f::equal("e89-cold-authoritative", &a, &b);
    let a = f::draw(&mut actual, &context, &views);
    let b = f::draw(&mut baseline, &context, &views);
    f::equal("e89-clean-root-consumer", &a, &b);
    observation::same_sets(&actual, &baseline, &context, "e89-clean");
    observation::coarse(&actual, &context, "e89-clean-coarse");
    let runs = &actual.scene.mesh.indirect_runs.visible.surface;
    assert!(runs.iter().any(|r| r.bins.end - r.bins.start >= 2));
    assert!(actual.scene.draw_count_active_views[..2].iter().all(|v| *v));
    assert!(actual
        .diagnostics()
        .passes
        .contains(&ProductionPass::GpuDrawCount));
    assert!(
        actual
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls
            > 0
    );
    lifecycle::frames(&mut actual, &mut baseline, &context, &views);
    rebuild::verify(&mut actual, &mut baseline, &context, &views);
    variants::verify(&context, &scene, &assets, &views);
    budget::verify(&context, &scene, &assets, &views);
    lifecycle::last_owner(actual, &context);
}
