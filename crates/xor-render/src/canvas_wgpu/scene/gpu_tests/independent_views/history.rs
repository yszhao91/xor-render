//! 实际GPU历史按逻辑相机签名隔离；取消/恢复不借CPU选层结果。
use super::{fixture as f, *};
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasLayerMask, CanvasProjection},
    production::SpatialAaMode,
};
mod cancellation;
mod observation;
mod selected_delta;
use observation::State;

#[test]
#[ignore = "真实GPU：四view实际LOD历史重排/cut/mask/NoRender取消恢复、14BG稳态与selected仅Meta32"]
fn independent_views_actual_history_and_bindings_follow_identity_and_cancel_recovery() {
    let context = f::context(false);
    let (mut scene, assets) = f::data();
    scene.objects.truncate(1);
    scene.objects[0].position = [0.0; 3];
    scene.objects[0].scale = [1.0; 3];
    scene.objects[0].layers = CanvasLayerMask::ALL;
    let mut requests = f::views();
    for request in &mut requests {
        request.view_camera.as_mut().unwrap().camera.projection = CanvasProjection::Orthographic {
            vertical_size: 5.0,
            near: 0.1,
            far: 100.0,
        };
    }
    let config = ProductionRendererConfig {
        mesh_lod_screen_error_pixels: 1.6,
        ..f::config(true, false, SpatialAaMode::Disabled)
    };
    let mut actual = f::renderer(&context, &scene, &assets, config);
    actual.set_gizmo_mode(CanvasGizmoMode::Hidden);
    f::draw(&mut actual, &context, &requests);
    let first = State::read(&actual, &context, "e50-history-initial");
    first.assert_rows();
    assert_eq!(first.selected[..3], [1; 3], "48*.125/5=1.2进入0.8*1.6粗层");
    let owners = actual.scene.lod.as_ref().unwrap().test_allocation_owners();
    let groups = actual
        .scene
        .lod
        .as_ref()
        .unwrap()
        .test_frame_bindings()
        .unwrap();

    requests[0].view_camera.as_mut().unwrap().camera.position[0] += 0.1;
    f::draw(&mut actual, &context, &requests);
    let moved = State::read(&actual, &context, "e50-history-pose");
    assert_eq!(moved.tokens(), first.tokens(), "连续pose不清历史");
    requests.swap(0, 2);
    f::draw(&mut actual, &context, &requests);
    let reordered = State::read(&actual, &context, "e50-history-reorder");
    assert_eq!(reordered.token(0), first.token(2));
    assert_eq!(reordered.token(1), first.token(1));
    assert_eq!(reordered.token(2), first.token(0));
    assert_eq!(
        reordered.history, first.history,
        "输出slot换位不改逻辑历史行"
    );
    observation::same_owners(&actual, &owners);
    assert!(
        groups.test_same_groups(
            &actual
                .scene
                .lod
                .as_ref()
                .unwrap()
                .test_frame_bindings()
                .unwrap()
        ),
        "仅相机/slot变化不能冷建14资源BG"
    );

    let camera = requests[0].view_camera.as_mut().unwrap();
    camera.cut_revision += 1;
    camera.camera.projection = CanvasProjection::Orthographic {
        vertical_size: 4.0,
        near: 0.1,
        far: 100.0,
    };
    f::draw(&mut actual, &context, &requests);
    let cut = State::read(&actual, &context, "e50-history-cut");
    assert_ne!(cut.token(0), reordered.token(0));
    assert_eq!(&cut.tokens()[1..], &reordered.tokens()[1..]);
    assert_eq!(
        &cut.selected[..3],
        &[0, 1, 1],
        "cut只冷自己的1.5px源，其余保留粗层"
    );
    cut.assert_rows();
    requests[0].view_camera.as_mut().unwrap().camera.cull_mask = CanvasLayerMask::NONE;
    f::draw(&mut actual, &context, &requests);
    let masked = State::read(&actual, &context, "e50-history-zero");
    assert_ne!(masked.token(0), cut.token(0));
    assert_eq!(
        masked.row(0),
        &[0; 8],
        "mask0是真实空资格，不是ALL sentinel"
    );
    assert_eq!(&masked.tokens()[1..], &cut.tokens()[1..]);

    requests[0].view_camera.as_mut().unwrap().camera.cull_mask = CanvasLayerMask::ALL;
    let canceled = f::encode(&mut actual, &context, &requests).unwrap();
    assert_eq!(
        State::read(&actual, &context, "e50-history-unsubmitted").history,
        masked.history
    );
    super::super::scene_msaa::fixture::encode(
        &mut actual,
        &context,
        f::EXTENT,
        &[],
        1,
        true,
        false,
    )
    .unwrap()
    .submit(&context);
    assert_eq!(
        State::read(&actual, &context, "e50-history-no-render").history,
        masked.history,
        "NoRender只重放Copy，不能执行Select推进GPU历史"
    );
    assert!(actual.scene.lod_active_views.iter().all(|active| !active));
    drop(canceled);
    // NoRender已实际完成旧Copy journal；原命令取消不能被当成全取消。
    f::draw(&mut actual, &context, &requests);
    observation::same_owners(&actual, &owners);
    assert!(groups.test_same_groups(
        &actual
            .scene
            .lod
            .as_ref()
            .unwrap()
            .test_frame_bindings()
            .unwrap()
    ));
    let recovered = cancellation::verify(
        &mut actual,
        &context,
        &mut scene,
        &assets,
        config,
        &requests,
    );
    selected_delta::verify(&mut actual, &context, &requests, &recovered);
}
