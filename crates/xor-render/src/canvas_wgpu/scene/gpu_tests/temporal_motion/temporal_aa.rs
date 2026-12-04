//! 一个真实TAA提交/取消/费用综合；复用E68的原工厂、设备与公共附件消费者。
use super::*;
use crate::{
    canvas_wgpu::scene::temporal::{TemporalBindingsSnapshot, TemporalColorBindingsSnapshot},
    production::TemporalAaMode,
};
use xor_gpu::GpuContext;
mod capture;
mod gates;
mod owners;
mod probe;
mod versions;

fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        temporal_aa: TemporalAaMode::Taa,
        ..fixture::config(SceneMsaaMode::Disabled, 0)
    }
}
fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = fixture::scene();
    // 窄Blend保留真实非零覆盖，移动后同一提交版本必须同时保存HDR与旧覆盖。
    for object in &mut scene.objects {
        if object.id == "blend-excluded" {
            object.scale = [0.3, 0.6, 1.0];
            object.position[0] = -0.55;
        }
        if object.id != "front-original" {
            object.material.inline_surface.emissive_color = [0.8, 0.1, 0.2];
        }
    }
    (scene, assets)
}

#[test]
#[ignore = "真实GPU：TAA actual late inputs、迟交/取消、NoRender与原费用原子退款"]
fn production_temporal_aa_history_submission_cancel_and_owner_versions_are_atomic() {
    let context = super::super::shared_surface::fixture::context(false);
    let (scene, assets) = scene();
    let mut renderer = fixture::renderer(&context, &scene, &assets, config());
    let requests = fixture::requests();
    let ledgers = super::owners::Ledgers::new(&renderer);
    let mut observed = Vec::new();
    let last = versions::submitted_and_cancelled(&mut renderer, &context, &requests, &mut observed);
    owners::no_render_and_retire(
        &mut renderer,
        &context,
        &requests,
        &ledgers,
        &mut observed,
        &last,
    );
    versions::reorder_and_recovery(&mut renderer, &context, &requests, &mut observed);
    gates::budget_rejection(&context, &scene, &assets, &requests);
    // GPU命令、历史与旧BG实际owner独立；renderer退出不能提前退付。
    let pending = capture::encode(&mut renderer, &context, &requests).unwrap();
    drop(renderer);
    ledgers.held();
    let final_capture = capture::submit(pending, &context, "e69-history-renderer-dropped-submit");
    final_capture.valid(true);
    super::super::target_budget::support::wait(context.device());
    ledgers.save("e69-history-old-observers-held");
    assert!(ledgers.used()[2] > 0 && ledgers.used()[5] > 0);
    drop(observed);
    ledgers.save("e69-history-final-zero");
    ledgers.zero();
}
