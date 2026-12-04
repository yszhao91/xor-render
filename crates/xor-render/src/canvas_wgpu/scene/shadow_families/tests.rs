//! 无GPU的阴影整批准入/退款合同；实际旧BG/命令/Texture寿命由统一GPU专项验证。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::{
        CanvasRenderError, camera::OrbitCamera, resource_budget::ResourceBudget,
        views::FrameViewsPlan,
    },
    production::{DirectionalShadowMode, ShadowQuality},
};

pub(super) fn views(explicit: &[bool]) -> FrameViewsPlan {
    let requests: Vec<_> = explicit
        .iter()
        .enumerate()
        .map(|(index, &explicit)| RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            id: format!("view-{index}"),
            rect: PhysicalCanvasRect::new(index as u32 * 100, 0, 100, 100),
            profile: RenderCanvasProfile::Scene3D,
            clear_color: [0.0; 4],
            view_camera: explicit.then_some(RenderViewCamera {
                visibility_distance: Default::default(),
                camera: CanvasSceneCamera {
                    position: [0.0, 0.0, 5.0],
                    rotation_degrees: [0.0; 3],
                    target: Some([0.0; 3]),
                    up: Some([0.0, 1.0, 0.0]),
                    cull_mask: CanvasLayerMask::default_camera(),
                    projection: CanvasProjection::Perspective {
                        vertical_fov_degrees: 60.0,
                        near: 0.1,
                        far: 10.0,
                    },
                },
                cut_revision: 0,
            }),
        })
        .collect();
    FrameViewsPlan::plan(&requests, [1000, 100], &OrbitCamera::default(), u32::MAX).unwrap()
}

#[test]
fn explicit_ids_and_single_legacy_family_have_real_unique_descriptor_fees() {
    let views = views(&[true, false, true, false]);
    let budget = ResourceBudget::with_initial(u64::MAX, 0).0;
    let plan = ShadowFamilyState::default()
        .plan(
            &wgpu::Limits::default(),
            &views,
            ShadowQuality::Low,
            DirectionalShadowMode::Single,
            &budget,
        )
        .unwrap();
    assert_eq!(plan.resource_layouts().len(), 3);
    assert_eq!(budget.used_bytes(), 3 * 1024 * 1024 * 4);
    assert_eq!(plan.family_index_for_view(0), Some(0));
    assert_eq!(plan.family_index_for_view(1), Some(1));
    assert_eq!(plan.family_index_for_view(2), Some(2));
    assert_eq!(plan.family_index_for_view(3), Some(1));
    assert!(matches!(
        plan.resource_layouts()[1].key,
        ShadowFamilyKey::Legacy
    ));
    let layout_key = plan.layout_key();
    drop(plan);
    assert_eq!(budget.used_bytes(), 3 * 1024 * 1024 * 4);
    drop(layout_key);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn disabled_many_views_share_one_four_byte_fallback_not_many_empty_images() {
    let views = views(&[true, true, false]);
    let budget = ResourceBudget::with_initial(4, 0).0;
    let plan = ShadowFamilyState::default()
        .plan(
            &wgpu::Limits::default(),
            &views,
            ShadowQuality::Disabled,
            DirectionalShadowMode::Single,
            &budget,
        )
        .unwrap();
    assert_eq!(plan.resource_layouts().len(), 1);
    assert_eq!(plan.resource_layouts()[0].logical_bytes, 4);
    assert_eq!(plan.resource_layouts()[0].resolution, 1);
    assert_eq!(budget.used_bytes(), 4);
    for slot in 0..3 {
        assert_eq!(plan.family_index_for_view(slot), Some(0));
    }
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn whole_family_bundle_rejects_before_gpu_with_seed_and_old_versions_still_charged() {
    let bytes = 1024 * 1024 * 4;
    let (budget, seed) = ResourceBudget::with_initial(bytes * 2 + 8192 - 1, 8192);
    let result = ShadowFamilyState::default().plan(
        &wgpu::Limits::default(),
        &views(&[true, true]),
        ShadowQuality::Low,
        DirectionalShadowMode::Single,
        &budget,
    );
    assert!(
        matches!(result,Err(CanvasRenderError::GpuResourceBudgetExceeded {requested_bytes,reserved_bytes:8192,..}) if requested_bytes==bytes*2)
    );
    assert_eq!(budget.used_bytes(), 8192);
    drop(seed);
    let retry = ShadowFamilyState::default()
        .plan(
            &wgpu::Limits::default(),
            &views(&[true, true]),
            ShadowQuality::Low,
            DirectionalShadowMode::Single,
            &budget,
        )
        .unwrap();
    assert_eq!(budget.used_bytes(), bytes * 2);
    drop(retry);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn no_render_never_allocates_disabled_fallback_or_bypasses_a_future_low_quota() {
    let empty_views = FrameViewsPlan::plan(&[], [0, 0], &OrbitCamera::default(), u32::MAX).unwrap();
    let budget = ResourceBudget::with_initial(0, 0).0;
    let state = ShadowFamilyState::default();
    let plan = state
        .plan(
            &wgpu::Limits::default(),
            &empty_views,
            ShadowQuality::Disabled,
            DirectionalShadowMode::Single,
            &budget,
        )
        .unwrap();
    assert!(!plan.has_renderable_views());
    assert!(plan.resource_layouts().is_empty());
    assert_eq!(budget.used_bytes(), 0);
    assert!(
        state
            .plan(
                &wgpu::Limits::default(),
                &views(&[false]),
                ShadowQuality::Disabled,
                DirectionalShadowMode::Single,
                &budget
            )
            .is_err()
    );
    assert_eq!(budget.limit_bytes(), 0);
}

#[test]
fn actual_device_dimension_rejects_family_before_any_reservation() {
    let limits = wgpu::Limits {
        max_texture_dimension_2d: 512,
        ..Default::default()
    };
    let budget = ResourceBudget::with_initial(u64::MAX, 0).0;
    assert!(matches!(
        ShadowFamilyState::default().plan(
            &limits,
            &views(&[true]),
            ShadowQuality::Low,
            DirectionalShadowMode::Single,
            &budget
        ),
        Err(CanvasRenderError::InvalidFrameTargetExtent {
            shadow_resolution: 1024,
            ..
        })
    ));
    assert_eq!(budget.used_bytes(), 0);
}
