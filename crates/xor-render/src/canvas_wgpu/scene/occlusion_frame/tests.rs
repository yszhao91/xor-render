//! 桥的真实输入/版本合同；不创建GPU，不把这些合同算作producer已验收。
use super::super::occlusion::OcclusionProducerError;
use super::{
    error::{map, next_revision},
    planning::views as test_views,
};
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest},
    canvas_wgpu::{
        CanvasRenderError, camera::OrbitCamera, resource_budget::ResourceBudgetError,
        views::FrameViewsPlan,
    },
    production::ProductionRendererConfig,
};

#[test]
fn full_revision_has_no_side_effect_and_exhaustion_has_its_own_error() {
    let current = 41;
    assert_eq!(next_revision(current, false).unwrap(), 41);
    let refused_plan = next_revision(current, true).unwrap();
    assert_eq!(refused_plan, 42);
    // 纯计划丢弃后再试仍得到同一号；只有真正commit才改变Scene持久值。
    assert_eq!(next_revision(current, true).unwrap(), refused_plan);
    assert_eq!(next_revision(u64::MAX, false).unwrap(), u64::MAX);
    assert_eq!(
        next_revision(u64::MAX, true),
        Err(CanvasRenderError::SceneOcclusionRevisionExhausted)
    );
}

#[test]
fn clipped_slots_and_nonzero_rect_are_identical_to_the_real_scene_uniform_inputs() {
    let request = |id: &str, rect, profile| RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: id.into(),
        rect,
        profile,
        clear_color: [0.0; 4],
        view_camera: None,
    };
    let input = [
        request(
            "outside",
            PhysicalCanvasRect::new(100, 5, 1, 1),
            RenderCanvasProfile::Scene3D,
        ),
        request(
            "first",
            PhysicalCanvasRect::new(7, 9, 20, 30),
            RenderCanvasProfile::Cad,
        ),
        request(
            "last",
            PhysicalCanvasRect::new(90, 60, 20, 30),
            RenderCanvasProfile::Game,
        ),
    ];
    let actual =
        FrameViewsPlan::plan(&input, [100, 80], &OrbitCamera::default(), u32::MAX).unwrap();
    let views = test_views(&actual);
    assert_eq!(views.len(), 2);
    assert_eq!((views[0].slot, views[0].rect), (0, [7, 9, 20, 30]));
    assert_eq!((views[1].slot, views[1].rect), (1, [90, 60, 10, 20]));
    for (slot, (view, request)) in views.iter().zip(actual.requests()).enumerate() {
        assert_eq!(view.slot as usize, slot);
        assert_eq!(view.rect[0], request.rect.x);
        assert_eq!(view.rect[1], request.rect.y);
    }
    assert!(
        test_views(
            &FrameViewsPlan::plan(&input, [0, 0], &OrbitCamera::default(), u32::MAX).unwrap()
        )
        .is_empty()
    );
}

#[test]
fn producer_is_default_off_and_explicit_zero_budget_survives_sanitization() {
    let config = ProductionRendererConfig::default();
    assert!(!config.gpu_occlusion_producer);
    assert_eq!(config.occlusion_producer_budget_bytes, 512 * 1024 * 1024);
    let config = ProductionRendererConfig {
        gpu_occlusion_producer: true,
        occlusion_producer_budget_bytes: 0,
        ..config
    }
    .sanitized();
    assert!(config.gpu_occlusion_producer);
    assert_eq!(config.occlusion_producer_budget_bytes, 0);
}

#[test]
fn local_budget_and_device_rejection_keep_precise_typed_facts() {
    assert_eq!(
        map(OcclusionProducerError::Budget {
            requested_bytes: 29,
            error: ResourceBudgetError::Capacity {
                required_bytes: 110,
                limit_bytes: 100
            },
        }),
        CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "当前帧遮挡producer全部活版本逻辑容量",
            requested_bytes: 29,
            reserved_bytes: 81,
            max_bytes: 100,
        }
    );
    assert_eq!(
        map(OcclusionProducerError::DeviceCapacity {
            resource: "actual whole table",
            bytes: 3004,
            limit: 3000
        }),
        CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "actual whole table",
            required_bytes: 3004,
            max_bytes: 3000
        }
    );
    assert_eq!(
        map(OcclusionProducerError::InvalidInput(
            "scope is not revision"
        )),
        CanvasRenderError::InvalidSceneOcclusion {
            reason: "scope is not revision"
        }
    );
}
