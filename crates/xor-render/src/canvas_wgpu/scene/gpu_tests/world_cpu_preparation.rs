//! 真实后台候选与世界源联合安装；独立局部参考验证画面，不以局部回转冒充世界精度。
use super::scene_msaa::fixture;
use super::*;
use crate::{
    canvas::{CanvasPointerButton, CanvasPointerInput, CanvasPointerPhase},
    canvas_scene::{CanvasGizmoMode, CanvasInteractionMode, CanvasObjectDragPhase},
    canvas_wgpu::SceneCpuProfile,
    canvas_world::{CanvasWorldFrame, CanvasWorldSceneSnapshot},
    production::{RenderAssetSnapshot, SceneMsaaMode},
};
use std::sync::{atomic::AtomicBool, Arc};
#[path = "world_cpu_preparation/reference_meshes.rs"]
mod reference_meshes;
#[path = "world_cpu_preparation/refusal.rs"]
mod refusal;
#[path = "world_cpu_preparation/support.rs"]
mod support;
#[path = "world_cpu_preparation/transform_delta.rs"]
mod transform_delta;

#[test]
#[ignore = "真实GPU：原世界持续可绘、后台f64候选跨原点安装、旧拖动取消及独立像素oracle"]
fn world_cpu_preparation_atomic_rebase_keeps_old_frame_until_install() {
    let context = fixture::context();
    let config = fixture::config(SceneMsaaMode::Disabled, 256 << 20);
    let (mut local, assets) = fixture::triangle();
    local.objects[0].selected = true;
    local.objects[0].pick_path = vec![[-0.75, 0.0, 0.0], [0.75, 0.0, 0.0]];
    let old_frame = CanvasWorldFrame::new([100_000.; 3], 1e-6).unwrap();
    let old_source = support::world(&local, old_frame.origin());
    let mut actual = support::renderer(&context, config);
    actual.set_assets(&assets);
    actual.set_world_scene(&old_source, old_frame).unwrap();
    let baseline = support::capture(&mut actual, &context, "world-cpu-old");
    actual
        .set_world_workplane(old_frame.origin(), [0., 0., 1.], true)
        .unwrap();
    let drag = actual.handle_pointer_inputs(
        &[
            support::pointer(CanvasPointerPhase::Down, CanvasPointerButton::Left, 0.5),
            support::pointer(CanvasPointerPhase::Move, CanvasPointerButton::Left, 0.55),
        ],
        2.0,
    );
    assert_eq!(drag.object_drag_interactions.len(), 1);
    assert_eq!(
        drag.object_drag_interactions[0].phase,
        CanvasObjectDragPhase::Begin
    );

    let target = CanvasWorldFrame::new([1_737_400., -100_000., 100_000.], 1e-6).unwrap();
    let mut next_local = local.clone();
    next_local.objects[0].position[0] = 0.25;
    next_local.objects[0].scale = [1.25, 0.75, 1.];
    let next_source = support::world(&next_local, target.origin());
    let profile = actual
        .scene_cpu_profile()
        .unwrap()
        .for_request(CanvasGizmoMode::Hidden, target);
    let (p, s, a) = (profile.clone(), next_source.clone(), assets.clone());
    let worker = std::thread::spawn(move || p.prepare_world(&s, &a, &AtomicBool::new(false)));
    assert_eq!(actual.world_frame(), old_frame);
    assert_eq!(actual.scene_snapshot(), &local);
    assert_eq!(actual.asset_snapshot, assets);
    let during = support::capture(&mut actual, &context, "world-cpu-during-worker");
    assert_eq!(during, baseline);
    let prepared = worker.join().unwrap().unwrap();
    let receipt = prepared.receipt();
    actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &next_source, &assets, target)
        .unwrap();
    assert_eq!(actual.world_frame(), target);
    assert_eq!(actual.scene_snapshot(), &next_local);
    assert_eq!(actual.interaction_mode, CanvasInteractionMode::Navigate);
    let cancellations = actual.take_world_cancellations();
    assert_eq!(cancellations.len(), 1);
    assert_eq!(cancellations[0].world_frame, old_frame);
    let cancelled = &cancellations[0].outcome.object_drag_interactions[0];
    assert_eq!(cancelled.phase, CanvasObjectDragPhase::Cancel);
    assert_eq!(
        cancelled.start_world,
        drag.object_drag_interactions[0].start_world
    );
    assert!(actual.take_world_cancellations().is_empty());
    let current = support::capture(&mut actual, &context, "world-cpu-installed");
    let mut reference = support::renderer(&context, config);
    reference.set_assets(&assets);
    reference.set_scene(&next_local);
    let expected = support::capture(&mut reference, &context, "world-cpu-local-oracle");
    assert_eq!(current, expected);
    assert_ne!(
        current, baseline,
        "TRS 确实改变了实际覆盖，不能用同一张背景图比较"
    );
    assert_eq!(
        actual.diagnostics().preparation.scene_cpu_worker_receipt,
        Some(receipt)
    );

    // 正交夹具锁定观察方向，采用实际中键平移；同框架更新不能重置用户导航。
    let navigation = actual.handle_pointer_inputs(
        &[
            support::pointer(CanvasPointerPhase::Down, CanvasPointerButton::Middle, 0.5),
            support::pointer(CanvasPointerPhase::Move, CanvasPointerButton::Middle, 0.6),
            support::pointer(CanvasPointerPhase::Up, CanvasPointerButton::Middle, 0.6),
        ],
        2.0,
    );
    assert!(navigation.camera_changed);
    let navigated = actual.camera_state();
    assert_ne!(navigated.position, next_local.camera.unwrap().position);
    let mut updated_assets = assets.clone();
    updated_assets.meshes[0].revision += 1;
    let prepared = profile
        .prepare_world(&next_source, &updated_assets, &AtomicBool::new(false))
        .unwrap();
    actual
        .install_prepared_world_scene_cpu_with_sources(
            prepared,
            &next_source,
            &updated_assets,
            target,
        )
        .unwrap();
    assert_eq!(actual.camera_state(), navigated);
    assert_eq!(actual.asset_snapshot, updated_assets);
    assert!(actual.take_world_cancellations().is_empty());
    let _ = support::capture(&mut actual, &context, "world-cpu-same-frame-source-update");
}
