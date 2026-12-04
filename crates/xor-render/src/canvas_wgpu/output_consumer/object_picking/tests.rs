//! 单击边界、输入失效与实际metadata门的纯合同；不声称GPU已执行。
use super::*;
use crate::canvas::{
    CanvasAuxiliaryOutputs, PhysicalCanvasRect, RenderCanvasProfile, RenderViewCamera,
};
use crate::canvas_wgpu::{
    CanvasDepthConvention, CanvasMotionVectorConvention, CanvasSurfaceResolve,
};

fn view() -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "scene".into(),
        rect: PhysicalCanvasRect::new(40, 60, 200, 100),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        view_camera: Some(RenderViewCamera {
            camera: test_camera(),
            cut_revision: 7,
            visibility_distance: Default::default(),
        }),
        auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
    }
}

fn test_camera() -> crate::canvas_scene::CanvasSceneCamera {
    crate::canvas_scene::CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
        position: [0.0, 0.0, 5.0],
        rotation_degrees: [0.0; 3],
        target: Some([0.0; 3]),
        up: None,
        projection: crate::canvas_scene::CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100.0,
        },
    }
}
fn metadata() -> CanvasSurfaceOutputMetadata {
    CanvasSurfaceOutputMetadata {
        view_id: "scene".into(),
        rect: view().rect,
        target_extent: [640, 480],
        projection_extent: [200, 100],
        frame_index: 10,
        scene_revision: 4,
        identity_generation: 9,
        requested: CanvasAuxiliaryOutputs {
            object_id: true,
            ..CanvasAuxiliaryOutputs::NONE
        },
        source_sample_count: 1,
        depth_convention: CanvasDepthConvention::ReverseZeroToOne,
        resolve: CanvasSurfaceResolve::NearestDepthSample,
        motion_convention: CanvasMotionVectorConvention::CurrentMinusPreviousViewUv,
        inverse_view_projection: [0.0; 16],
        world_frame: Default::default(),
    }
}

#[test]
fn e87_object_pick_guards_author_camera_identity_scene_extent_and_latest_input() {
    let view = view();
    assert_eq!(input::pixel(&view, [0.25, 0.5]), Some([90, 110]));
    assert_eq!(input::pixel(&view, [1.0, 1.0]), Some([239, 159]));
    assert_eq!(input::pixel(&view, [f32::NAN, 0.5]), None);
    let mut next = view.clone();
    next.auxiliary_outputs.object_id = true;
    assert!(
        completion::same_view(&view, &next),
        "内部附件请求不改变作者相机身份"
    );
    next.view_camera.as_mut().unwrap().cut_revision += 1;
    assert!(!completion::same_view(&view, &next));
    let old = metadata();
    let mut current = old.clone();
    current.frame_index += 1;
    current.inverse_view_projection[0] = 0.25;
    assert!(completion::same_output(&old, &current, [640, 480]));
    current.scene_revision += 1;
    assert!(
        !completion::same_output(&old, &current, [640, 480]),
        "相同ID目录不能绕过scene变化"
    );
    current = old.clone();
    current.identity_generation += 1;
    assert!(!completion::same_output(&old, &current, [640, 480]));
    assert!(!completion::same_output(&old, &old, [800, 600]));
    let mut queue = CanvasObjectPickQueue {
        latest: Some(Request {
            sequence: 0,
            view,
            camera: test_camera(),
            scene_revision: 4,
            pixel: [90, 110],
            cpu: Default::default(),
            double_click: false,
        }),
        ..Default::default()
    };
    assert!(queue.is_pending());
    queue.reset();
    assert_eq!(queue.sequence, 1);
    assert!(!queue.is_pending());
    check_budget();
    use crate::canvas_wgpu::CanvasRenderError;
    assert!(input::optional_id_rejection(
        &CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "共享对象来源身份Buffer",
            required_bytes: 8,
            max_bytes: 4,
        }
    ));
    assert!(!input::optional_id_rejection(
        &CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "主图几何",
            required_bytes: 8,
            max_bytes: 4,
        }
    ));
    assert!(!input::optional_id_rejection(
        &CanvasRenderError::SceneProgramBudgetExceeded {
            prepared_pipelines: 63,
            requested_pipelines: 5,
            max_pipelines: 64,
        }
    ));
    let mut target = CanvasInputOutcome {
        camera_changed: true,
        workplane_clicks: vec![[1.0; 3]],
        ..Default::default()
    };
    merge_object_pick_selection(
        &mut target,
        CanvasInputOutcome {
            selection_requested: true,
            picked_object_id: Some("actual".into()),
            ..Default::default()
        },
    );
    assert!(target.camera_changed && target.selection_requested);
    assert_eq!(
        target.workplane_clicks,
        [[1.0; 3]],
        "晚选择不覆盖已交付的精密事务"
    );
}

fn check_budget() {
    use crate::production::{ProductionFrameDiagnostics, ProductionRendererConfig};
    let mut d = ProductionFrameDiagnostics::default();
    let mut config = ProductionRendererConfig {
        scene_optional_pipeline_limit: 17,
        target_budget_bytes: 3492,
        ..Default::default()
    };
    assert!(budget::unsupported(&d, &config, [10, 8], false).is_some());
    d.scene_programs.recorded = true;
    d.frame_target_memory.recorded = true;
    d.scene_table_buffer_memory.recorded = true;
    d.frame_target_memory.current_capacity_bytes = 1000;
    d.frame_target_memory.live_capacity_bytes = 1500;
    d.scene_table_buffer_memory.reference_capacity_bytes = 128;
    assert!(budget::unsupported(&d, &config, [10, 8], false).is_none());
    config.scene_optional_pipeline_limit = 16;
    assert!(budget::unsupported(&d, &config, [10, 8], false).is_some());
    config.scene_optional_pipeline_limit = 17;
    config.target_budget_bytes = 3491;
    assert!(budget::unsupported(&d, &config, [10, 8], false).is_some());
    config.target_budget_bytes = u64::MAX;
    assert!(budget::unsupported(&d, &config, [u32::MAX; 2], false).is_some());
    config.target_budget_bytes = 1500;
    d.scene_programs.prepared_pipelines = 9;
    config.scene_optional_pipeline_limit = 9;
    let metadata = metadata();
    assert!(!budget::reusable(Some(&metadata), true, &d, 4, [640, 480]));
    d.shared_surface.recorded = true;
    d.shared_surface.identity_capacity_bytes = 32;
    assert!(budget::reusable(Some(&metadata), true, &d, 4, [640, 480]));
    assert!(!budget::reusable(Some(&metadata), false, &d, 4, [640, 480]));
    assert!(!budget::reusable(Some(&metadata), true, &d, 5, [640, 480]));
    assert!(budget::unsupported(&d, &config, [640, 480], true).is_none());
    config.target_budget_bytes = 1499;
    assert!(budget::unsupported(&d, &config, [640, 480], true).is_some());
}
