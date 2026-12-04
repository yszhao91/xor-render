//! 真实解析目录的history签名合同：pose连续，cut/投影/mask/extent独立失效。
use super::state::LodViewHistory;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasLayerMask, CanvasProjection},
    canvas_wgpu::{camera::OrbitCamera, views::FrameViewsPlan},
};

fn requests() -> Vec<RenderCanvasRequest> {
    let camera = OrbitCamera::default().scene_camera();
    (0..2)
        .map(|slot| RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            id: format!("view-{slot}"),
            rect: PhysicalCanvasRect::new(slot * 64, 0, 64, 64),
            profile: RenderCanvasProfile::Scene3D,
            clear_color: [0.0; 4],
            view_camera: Some(RenderViewCamera {
                visibility_distance: Default::default(),
                camera,
                cut_revision: 1,
            }),
        })
        .collect()
}

fn views(requests: &[RenderCanvasRequest]) -> FrameViewsPlan {
    FrameViewsPlan::plan(requests, [256, 128], &OrbitCamera::default(), u32::MAX).unwrap()
}

#[test]
fn actual_view_pose_and_reorder_preserve_identity_but_cut_colds_only_its_owner() {
    let mut registry = LodViewHistory::default();
    let mut requests = requests();
    let first = registry.plan_views(&views(&requests), false, true).unwrap();
    let original = [first.for_view(0), first.for_view(1)];
    registry.commit(first);
    requests[0].view_camera.as_mut().unwrap().camera.position[0] += 0.5;
    let motion = registry.plan_views(&views(&requests), false, true).unwrap();
    assert_eq!(motion.for_view(0), original[0]);
    assert_eq!(motion.for_view(1), original[1]);
    requests.swap(0, 1);
    let reordered = registry.plan_views(&views(&requests), false, true).unwrap();
    assert_eq!(reordered.for_view(0), original[1]);
    assert_eq!(reordered.for_view(1), original[0]);
    requests[1].view_camera.as_mut().unwrap().cut_revision += 1;
    let cut = registry.plan_views(&views(&requests), false, true).unwrap();
    assert_eq!(cut.for_view(0), original[1]);
    assert_ne!(cut.for_view(1), original[0]);
    drop(cut);
    assert_eq!(registry.entries.iter().flatten().count(), 2);
}

#[test]
fn mask_projection_extent_and_binding_changes_do_not_invalidate_another_view() {
    let mut registry = LodViewHistory::default();
    let original_requests = requests();
    let first = registry
        .plan_views(&views(&original_requests), false, true)
        .unwrap();
    let original = [first.for_view(0), first.for_view(1)];
    registry.commit(first);
    for change in 0..6 {
        let mut input = original_requests.clone();
        match change {
            0 => input[0].view_camera.as_mut().unwrap().camera.cull_mask = CanvasLayerMask::NONE,
            1 => {
                input[0].view_camera.as_mut().unwrap().camera.projection =
                    CanvasProjection::Orthographic {
                        vertical_size: 4.0,
                        near: 0.1,
                        far: 100.0,
                    }
            }
            2 => input[0].rect.height = 63,
            3 => input[0].view_camera = None,
            4 => input[0].profile = RenderCanvasProfile::Game,
            5 => {
                input[0].view_camera.as_mut().unwrap().visibility_distance =
                    crate::canvas::CanvasVisibilityDistance::MaxDistance(100.0)
            }
            _ => unreachable!(),
        }
        let plan = registry.plan_views(&views(&input), false, true).unwrap();
        assert_ne!(plan.for_view(0), original[0], "change{change}");
        assert_eq!(plan.for_view(1), original[1]);
    }
    let no_render = registry
        .plan_views(&views(&original_requests), false, false)
        .unwrap();
    assert_eq!(no_render.for_view(0).words(), [0; 4]);
    assert!(no_render.entries.iter().all(Option::is_none));
    drop(no_render);
    assert_eq!(
        registry
            .plan_views(&views(&original_requests), false, true)
            .unwrap()
            .for_view(0),
        original[0]
    );
    registry.commit(
        registry
            .plan_views(&views(&original_requests[1..]), false, true)
            .unwrap(),
    );
    let returned = registry
        .plan_views(&views(&original_requests), false, true)
        .unwrap();
    assert_ne!(returned.for_view(0), original[0]);
    assert_eq!(returned.for_view(1), original[1]);
}

#[test]
fn active_subset_keeps_original_output_slot_and_does_not_borrow_slot_zero() {
    let registry = LodViewHistory::default();
    let requests = requests();
    let mut active = [false; 16];
    active[1] = true;
    let plan = registry
        .plan_active_views(&views(&requests), false, &active)
        .unwrap();
    assert_eq!(plan.for_view(0).words(), [0; 4]);
    assert_eq!(plan.for_view(1).words(), [0, 1, 0, 1]);
    assert_eq!(plan.entries.iter().flatten().count(), 1);
    assert_eq!(
        plan.entries[0].as_ref().unwrap().id.as_ref(),
        requests[1].id
    );
}
