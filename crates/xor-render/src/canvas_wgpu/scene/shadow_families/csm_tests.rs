//! 真descriptor准入的CPU合同；没有实际Texture/命令测试，不冒充GPU寿命证据。
use super::tests::views;
use super::*;
use crate::{
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
    production::{DirectionalShadowMode, ShadowQuality},
};

#[test]
fn csm_arrays_and_actual_aligned_uniforms_reserve_one_bundle_and_cancel_without_quota_raise() {
    let limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 256,
        ..Default::default()
    };
    let texture = 4 * 1024 * 1024 * 4_u64;
    // 两个继承view也必须独立CSM族，各4层；400B×2与selector16B×4真实对齐。
    let requested = texture * 2 + 512 * 2 + 256 * 4;
    let (budget, seed) = ResourceBudget::with_initial(requested + 63, 64);
    let state = ShadowFamilyState::default();
    assert!(
        matches!(state.plan(&limits,&views(&[false,false]),ShadowQuality::Low,DirectionalShadowMode::Cascades4,&budget),Err(CanvasRenderError::GpuResourceBudgetExceeded {requested_bytes,reserved_bytes:64,..}) if requested_bytes==requested)
    );
    assert_eq!(budget.used_bytes(), 64);
    assert_eq!(budget.limit_bytes(), requested + 63);
    drop(seed);
    let plan = state
        .plan(
            &limits,
            &views(&[false, false]),
            ShadowQuality::Low,
            DirectionalShadowMode::Cascades4,
            &budget,
        )
        .unwrap();
    assert_eq!(plan.resource_layouts().len(), 2);
    assert_eq!(plan.route_count(), 8);
    assert_eq!(plan.csm_uniform_layout().unwrap().capacity_bytes(), 1024);
    assert_eq!(plan.csm_uniform_layout().unwrap().binding_size(), 400);
    assert_eq!(plan.selector_uniform_layout().unwrap().binding_size(), 16);
    assert_eq!(
        plan.selector_uniform_layout().unwrap().capacity_bytes(),
        1024
    );
    assert_eq!(budget.used_bytes(), requested);
    assert!(matches!(
        plan.resource_layouts()[0].key,
        ShadowFamilyKey::InheritedSlot(0)
    ));
    let array_observer = plan.layout_key();
    drop(plan);
    assert_eq!(budget.used_bytes(), texture * 2);
    drop(array_observer);
    assert_eq!(budget.used_bytes(), 0);
    let disabled = state
        .plan(
            &limits,
            &views(&[true, true]),
            ShadowQuality::Disabled,
            DirectionalShadowMode::Cascades4,
            &budget,
        )
        .unwrap();
    assert_eq!(disabled.cascade_count(), 1);
    assert!(disabled.csm_uniform_layout().is_none());
    assert!(disabled.selector_uniform_layout().is_none());
    assert_eq!(budget.used_bytes(), 4);
}

#[test]
fn csm_actual_array_and_uniform_limits_fail_before_any_new_ticket() {
    let budget = ResourceBudget::with_initial(u64::MAX, 0).0;
    let state = ShadowFamilyState::default();
    let mut limits = wgpu::Limits {
        max_texture_array_layers: 2,
        ..Default::default()
    };
    assert!(matches!(
        state.plan(
            &limits,
            &views(&[true]),
            ShadowQuality::Low,
            DirectionalShadowMode::Cascades4,
            &budget
        ),
        Err(CanvasRenderError::UnsupportedShadowCascades {
            limit: "max_texture_array_layers",
            required: 4,
            available: 2
        })
    ));
    assert_eq!(budget.used_bytes(), 0);
    limits.max_texture_array_layers = 4;
    limits.max_uniform_buffer_binding_size = 399;
    assert!(
        state
            .plan(
                &limits,
                &views(&[true]),
                ShadowQuality::Low,
                DirectionalShadowMode::Cascades4,
                &budget
            )
            .is_err()
    );
    assert_eq!(budget.used_bytes(), 0);
    let limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 16,
        ..Default::default()
    };
    let plan = state
        .plan(
            &limits,
            &views(&[true]),
            ShadowQuality::Low,
            DirectionalShadowMode::Cascades2,
            &budget,
        )
        .unwrap();
    assert_eq!(plan.csm_uniform_layout().unwrap().capacity_bytes(), 400);
    assert_eq!(plan.selector_uniform_layout().unwrap().capacity_bytes(), 32);
}
