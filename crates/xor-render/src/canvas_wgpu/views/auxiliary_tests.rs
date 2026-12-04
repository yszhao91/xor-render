//! 共享附件的view资格在纯计划阶段一次验证，不改变旧相机继承与无效区域语义。
use super::FrameViewsPlan;
use crate::{
    canvas::{
        CanvasAuxiliaryOutputs, PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest,
    },
    canvas_wgpu::camera::OrbitCamera,
};

fn request(id: &str, x: u32, mask: CanvasAuxiliaryOutputs) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: id.into(),
        rect: PhysicalCanvasRect::new(x, 0, 32, 32),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0; 4],
        view_camera: None,
        auxiliary_outputs: mask,
    }
}

#[test]
fn auxiliary_views_validate_identity_without_changing_inherited_camera_projection() {
    let depth = CanvasAuxiliaryOutputs {
        depth: true,
        ..Default::default()
    };
    let normal = CanvasAuxiliaryOutputs {
        normal_roughness: true,
        ..Default::default()
    };
    let orbit = OrbitCamera::default();
    let requests = [request("depth", 0, depth), request("normal", 32, normal)];
    let plan = FrameViewsPlan::plan(&requests, [64, 24], &orbit, 7).unwrap();
    assert!(!plan.is_independent());
    assert_eq!(plan.auxiliary_outputs(), depth.union(normal));
    assert_eq!(plan.views()[0].auxiliary_outputs, depth);
    assert_eq!(plan.views()[1].auxiliary_outputs, normal);
    assert_eq!(plan.views()[0].camera.projection_extent(), [32, 24]);
    assert_eq!(plan.views()[0].cull_mask, 7);
    for invalid in [
        vec![request("", 0, depth)],
        vec![
            request("duplicate", 0, depth),
            request("duplicate", 32, normal),
        ],
        vec![
            request("a", 0, depth),
            request("b", 31, CanvasAuxiliaryOutputs::NONE),
        ],
        (0..17)
            .map(|i| request(&format!("v{i}"), i * 32, depth))
            .collect(),
    ] {
        assert!(FrameViewsPlan::plan(&invalid, [544, 32], &orbit, 7).is_err());
    }
}

#[test]
fn clipped_away_and_non_scene_requests_do_not_enable_auxiliary_resources() {
    let all = CanvasAuxiliaryOutputs {
        motion_vectors: false,
        depth: true,
        normal_roughness: true,
        object_id: true,
    };
    let mut ui = request("unused", 0, all);
    ui.profile = RenderCanvasProfile::TwoD;
    let requests = [
        ui,
        request("away", 64, all),
        request("legacy", 0, CanvasAuxiliaryOutputs::NONE),
    ];
    let plan = FrameViewsPlan::plan(&requests, [32, 32], &OrbitCamera::default(), 7).unwrap();
    assert_eq!(plan.views().len(), 1);
    assert!(plan.auxiliary_outputs().is_empty());
    assert_eq!(
        serde_json::from_str::<CanvasAuxiliaryOutputs>("{}").unwrap(),
        CanvasAuxiliaryOutputs::NONE
    );
    assert!(all.contains(CanvasAuxiliaryOutputs::NONE));
    assert_eq!(all.bits(), 7);
}
