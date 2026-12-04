//! 纯CPU原view/Controller反例：冷entry、同批/跨帧Click、重复Up、真正新Down及取消回执。
use super::*;
use crate::{
    canvas::{CanvasPointerButton, CanvasPointerPhase, PhysicalCanvasRect},
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasStandardView},
};

fn request(id: &str) -> RenderCanvasRequest {
    let mut camera = OrbitCamera::default();
    camera.standard_view(CanvasStandardView::Front);
    RenderCanvasRequest {
        id: id.into(),
        rect: PhysicalCanvasRect::new(0, 0, 400, 300),
        profile: RenderCanvasProfile::Scene3D,
        view_camera: Some(RenderViewCamera {
            camera: camera.scene_camera(),
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
        auxiliary_outputs: Default::default(),
        clear_color: [0.; 4],
    }
}
fn input(phase: CanvasPointerPhase, p: [f32; 2]) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x: p[0],
        normalized_y: p[1],
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    }
}
fn scene() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new(
            "original-body",
            CanvasSceneShape::Cube,
        )],
        ..Default::default()
    }
}
fn handle(
    states: &mut ViewInteractions,
    request: &RenderCanvasRequest,
    inputs: &[CanvasPointerInput],
    mode: CanvasInteractionMode,
    source: &CanvasSceneSnapshot,
) -> CanvasInputOutcome {
    let entry = states.entry(request).unwrap();
    entry.interaction.handle_inputs(
        &mut entry.navigation,
        source,
        CanvasGizmoMode::Hidden,
        mode,
        inputs,
        4. / 3.,
    )
}
#[test]
fn cold_view_domain_completion_consumes_same_batch_and_cross_frame_tails_but_new_down_restores_selection()
 {
    use CanvasPointerPhase::{Click, Down, Up};
    for same_batch in [false, true] {
        let mut states = ViewInteractions::default();
        let request = request("domain-cold");
        assert!(
            states.entries.is_empty(),
            "必须覆盖未曾走Navigate的P空选入口"
        );
        let cancelled = states.cancel_for_request(&request).unwrap();
        assert_eq!(cancelled, CanvasInputOutcome::default());
        assert_eq!(states.entries.len(), 1);
        let source = scene();
        let center = [0.5, 0.5];
        let tail = if same_batch {
            vec![input(Up, center), input(Click, center), input(Up, center)]
        } else {
            vec![input(Up, center), input(Up, center)]
        };
        let out = handle(
            &mut states,
            &request,
            &tail,
            CanvasInteractionMode::Navigate,
            &source,
        );
        assert!(
            !out.selection_requested
                && out.gizmo_interactions.is_empty()
                && out.object_drag_interactions.is_empty()
        );
        if !same_batch {
            let out = handle(
                &mut states,
                &request,
                &[input(Click, center)],
                CanvasInteractionMode::Navigate,
                &source,
            );
            assert!(!out.selection_requested, "跨帧尾Click不能新开选择");
        }
        let out = handle(
            &mut states,
            &request,
            &[input(Down, center), input(Up, center), input(Click, center)],
            CanvasInteractionMode::Navigate,
            &source,
        );
        assert!(
            out.selection_requested,
            "真正新Down必须解除原屏障，不能永久吞下一次点击"
        );
        assert_eq!(out.picked_object_id.as_deref(), Some("original-body"));
    }
}

#[test]
fn cold_view_completion_does_not_affect_another_view_or_require_a_tail_before_new_down() {
    use CanvasPointerPhase::{Click, Down, Up};
    let mut states = ViewInteractions::default();
    let a = request("a");
    let b = request("b");
    let source = scene();
    let center = [0.5, 0.5];
    states.cancel_for_request(&a).unwrap();
    let other = handle(
        &mut states,
        &b,
        &[input(Click, center)],
        CanvasInteractionMode::Navigate,
        &source,
    );
    assert_eq!(other.picked_object_id.as_deref(), Some("original-body"));
    let fresh = handle(
        &mut states,
        &a,
        &[input(Down, center), input(Up, center)],
        CanvasInteractionMode::Navigate,
        &source,
    );
    assert_eq!(fresh.picked_object_id.as_deref(), Some("original-body"));
    let mut invalid = request("");
    assert!(states.cancel_for_request(&invalid).is_err());
    invalid.id = "missing-camera".into();
    invalid.view_camera = None;
    assert!(states.cancel_for_request(&invalid).is_err());
    assert_eq!(states.entries.len(), 2, "坏request不得制造view状态");
}

#[test]
fn request_cancellation_returns_old_object_preview_once_and_preserves_camera_pose() {
    use CanvasPointerPhase::{Down, Move};
    let mut states = ViewInteractions::default();
    let request = request("preview");
    let mut source = scene();
    source.objects[0].selected = true;
    let mode = CanvasInteractionMode::SelectOnWorkplane {
        origin: [0.; 3],
        normal: [0., 0., 1.],
    };
    let preview = handle(
        &mut states,
        &request,
        &[input(Down, [0.5, 0.5]), input(Move, [0.6, 0.5])],
        mode,
        &source,
    );
    assert!(
        !preview.object_drag_interactions.is_empty(),
        "必须先存在原Controller真实预览"
    );
    let camera = states.entries[&request.id].navigation.view.scene_camera();
    let cancelled = states.cancel_for_request(&request).unwrap();
    assert_eq!(cancelled.object_drag_interactions.len(), 1);
    assert_eq!(
        cancelled.object_drag_interactions[0].phase,
        crate::canvas_scene::CanvasObjectDragPhase::Cancel
    );
    assert_eq!(
        states.entries[&request.id].navigation.view.scene_camera(),
        camera,
        "取消只能结束手势，不能复位orbit pose"
    );
    assert_eq!(
        states.cancel_for_request(&request).unwrap(),
        CanvasInputOutcome::default(),
        "旧Cancel只能取走一次"
    );
}

#[test]
fn request_cancellation_preserves_already_panned_original_view_camera() {
    let mut states = ViewInteractions::default();
    let mut request = request("panned");
    let original = request.view_camera.unwrap().camera;
    let mut down = input(CanvasPointerPhase::Down, [0.5, 0.5]);
    down.button = Some(CanvasPointerButton::Middle);
    let mut moved = input(CanvasPointerPhase::Move, [0.65, 0.55]);
    moved.button = Some(CanvasPointerButton::Middle);
    let out = handle(
        &mut states,
        &request,
        &[down, moved],
        CanvasInteractionMode::Navigate,
        &scene(),
    );
    assert!(
        out.camera_changed,
        "必须先沿真实原相机手势改变pose，不能用启动相机冒充保持"
    );
    let entry = states.entries.get_mut(&request.id).unwrap();
    // 与原Renderer同一相机回写合同；下一request携带当前真实pose，不能用过期启动参数测试。
    entry.source.camera = entry.navigation.view.scene_camera();
    request.view_camera = Some(entry.source);
    let panned = entry.source.camera;
    assert_ne!(panned.position, original.position);
    assert_eq!(
        states.cancel_for_request(&request).unwrap(),
        CanvasInputOutcome::default()
    );
    let entry = &states.entries[&request.id];
    assert_eq!(entry.navigation.view.scene_camera(), panned);
    for (actual, expected) in entry
        .navigation
        .orbit
        .scene_camera()
        .position
        .into_iter()
        .zip(panned.position)
    {
        assert!(
            (actual - expected).abs() < 1e-5,
            "取消只能闭合手势，不能复位已平移相机"
        );
    }
}
