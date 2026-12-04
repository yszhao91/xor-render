use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::Arc;

#[test]
fn admitted_batch_preserves_original_quota_rolls_back_and_charges_last_old_owner() {
    let limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 16,
        ..Default::default()
    };
    let source_bytes = 4480;
    let (budget, source) = ResourceBudget::with_initial(source_bytes + 6112 * 2, source_bytes);
    let plan = AdmittedDrawCountPlan::new(
        &limits,
        DrawCountSourceKind::Visible,
        &shared_routes(),
        7,
        3,
        &budget,
    )
    .unwrap()
    .unwrap();
    assert_eq!(budget.used_bytes(), source_bytes + 6112);
    assert_eq!(
        plan.leases.iter().map(|lease| lease.bytes()).sum::<u64>(),
        6112
    );
    let cold = Arc::clone(&plan.catalog);
    let old_output = plan.leases[3].clone();
    let replacement = AdmittedDrawCountPlan::admit(
        &limits,
        DrawCountSourceKind::Visible,
        Arc::clone(&cold),
        &budget,
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), source_bytes + 6112 * 2);
    assert!(!replacement.leases[3].same_allocation(&old_output));
    drop(replacement); // 后续联合计划失败，实际未创建的整批七票据自动退款。
    assert_eq!(budget.used_bytes(), source_bytes + 6112);
    drop(plan);
    assert_eq!(budget.used_bytes(), source_bytes + 3840);
    drop(old_output); // 元数据的last-owner合同，真正GPU/BG/host由GPU专项验证。
    assert_eq!(budget.used_bytes(), source_bytes);
    drop(source);
    assert_eq!(budget.used_bytes(), 0);

    let (tight, source) = ResourceBudget::with_initial(source_bytes + 6112 - 1, source_bytes);
    assert!(
        matches!(AdmittedDrawCountPlan::new(&limits, DrawCountSourceKind::Lod, &shared_routes(), 7, 3, &tight), Err(CanvasRenderError::GpuResourceBudgetExceeded { max_bytes, .. }) if max_bytes == source_bytes + 6112 - 1)
    );
    assert_eq!(tight.used_bytes(), source_bytes);
    assert_eq!(tight.limit_bytes(), source_bytes + 6112 - 1);
    drop(source);
    assert_eq!(tight.used_bytes(), 0);
}

#[test]
fn empty_and_raw_only_routes_do_not_allocate_count_seeds_or_raise_zero_quota() {
    let (budget, seed) = ResourceBudget::with_initial(0, 0);
    let limits = wgpu::Limits::default();
    for routes in [
        RouteRuns::default(),
        RouteRuns {
            surface: vec![run(0..1, 0, 0)],
            ..Default::default()
        },
    ] {
        assert!(
            AdmittedDrawCountPlan::new(
                &limits,
                DrawCountSourceKind::Visible,
                &routes,
                1,
                3,
                &budget
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(budget.used_bytes(), 0);
        assert_eq!(budget.limit_bytes(), 0);
    }
    drop(seed);
}
