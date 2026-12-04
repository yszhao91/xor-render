use super::super::view_key::{self, previous_view};
use crate::{
    canvas::{
        CanvasAuxiliaryOutputs, PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest,
        RenderViewCamera,
    },
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::{camera::OrbitCamera, views::FrameViewsPlan},
    canvas_world::CanvasWorldFrame,
};
fn request(id: &str, x: u32) -> RenderCanvasRequest {
    let mut outputs = CanvasAuxiliaryOutputs::NONE;
    outputs.motion_vectors = true;
    RenderCanvasRequest {
        id: id.into(),
        rect: PhysicalCanvasRect::new(x, 0, 32, 32),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0; 4],
        auxiliary_outputs: outputs,
        view_camera: Some(RenderViewCamera {
            camera: CanvasSceneCamera {
                position: [0.0, 0.0, 8.0],
                target: Some([0.0; 3]),
                up: Some([0.0, 1.0, 0.0]),
                rotation_degrees: [0.0; 3],
                cull_mask: CanvasLayerMask::default_camera(),
                projection: CanvasProjection::Perspective {
                    vertical_fov_degrees: 60.0,
                    near: 0.1,
                    far: 100.0,
                },
            },
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    }
}
fn parse(requests: &[RenderCanvasRequest]) -> Vec<view_key::TemporalView> {
    view_key::views(
        &FrameViewsPlan::plan(requests, [96, 64], &OrbitCamera::default(), u32::MAX).unwrap(),
    )
}
#[test]
fn temporal_logical_id_reorders_slots_and_continuous_camera_trs_keeps_history() {
    let old = parse(&[request("a", 0), request("b", 40)]);
    let mut b = request("b", 0);
    let camera = &mut b.view_camera.as_mut().unwrap().camera;
    camera.position = [1.0, 0.0, 9.0];
    camera.target = Some([0.5, 0.0, 0.0]);
    let now = parse(&[b, request("a", 40)]);
    let previous = previous_view(&now[0], &old).unwrap();
    assert_eq!(previous.slot, 1);
    assert_eq!(now[0].slot, 0);
    assert_ne!(previous.vp, now[0].vp);
    assert_eq!(previous_view(&now[1], &old).unwrap().slot, 0);
}
#[test]
fn temporal_cut_projection_crop_masks_profile_and_per_view_gap_are_invalid() {
    let old = parse(&[request("a", 0)]);
    for case in 0..6 {
        let mut request = request("a", 0);
        match case {
            0 => request.view_camera.as_mut().unwrap().cut_revision = 1,
            1 => {
                request.view_camera.as_mut().unwrap().camera.projection =
                    CanvasProjection::Orthographic {
                        vertical_size: 4.0,
                        near: 0.1,
                        far: 100.0,
                    }
            }
            2 => request.rect = PhysicalCanvasRect::new(80, 0, 32, 32),
            3 => request.view_camera.as_mut().unwrap().camera.cull_mask = CanvasLayerMask::NONE,
            4 => request.profile = RenderCanvasProfile::Scene3D,
            _ => request.id = "new".into(),
        }
        let now = parse(&[request]);
        assert!(previous_view(&now[0], &old).is_none());
        if case == 2 {
            // 真实右侧裁剪改变P的横向偏移，不借VP变化冒充projection资格。
            assert_ne!(now[0].key.projection[8], old[0].key.projection[8]);
        }
    }
    let mut gap = old.clone();
    gap[0].motion = false;
    assert!(previous_view(&old[0], &gap).is_none());
    let mut changed_lod = old.clone();
    changed_lod[0].lod = true;
    assert!(previous_view(&old[0], &changed_lod).is_none());
}
#[test]
fn temporal_catalog_origin_and_untracked_epoch_do_not_alias_old_domain() {
    let original = view_key::frame_key(1, CanvasWorldFrame::default(), true, 3, 0);
    assert_ne!(
        original,
        view_key::frame_key(2, CanvasWorldFrame::default(), true, 3, 0)
    );
    assert_ne!(
        original,
        view_key::frame_key(
            1,
            CanvasWorldFrame::new([100_000.0, 0.0, 0.0], 0.001).unwrap(),
            true,
            3,
            0
        )
    );
    assert_ne!(
        original,
        view_key::frame_key(1, CanvasWorldFrame::default(), true, 3, 1)
    );
    assert_ne!(
        original,
        view_key::frame_key(1, CanvasWorldFrame::default(), false, 3, 0)
    );
}
