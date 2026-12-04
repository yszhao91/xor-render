use super::support::*;
use crate::canvas_wgpu::CanvasRenderError;

/// 比较同设备、同来源的完整工作；只允许Diffuse的工作组到输出映射变化。
fn same_work(serial: &RecipePlan, cooperative: &RecipePlan) {
    assert_eq!(serial.diffuse_dispatch, DiffuseDispatch::SerialPixels);
    assert_eq!(cooperative.diffuse_dispatch, DiffuseDispatch::Workgroup64);
    assert_eq!(serial.evaluations, cooperative.evaluations);
    assert_eq!(serial.dfg_required, cooperative.dfg_required);
    assert_eq!(serial.recipes.len(), cooperative.recipes.len());
    assert_eq!(serial.slab.bytes, cooperative.slab.bytes);
    assert_eq!(serial.slab.stride, cooperative.slab.stride);
    for (index, (a, b)) in serial.recipes.iter().zip(&cooperative.recipes).enumerate() {
        assert_eq!(a.kind, b.kind);
        assert_eq!(a.evaluations, b.evaluations);
        assert_eq!(bytemuck::bytes_of(&a.params).len(), 64);
        assert_eq!(bytemuck::bytes_of(&a.params), bytemuck::bytes_of(&b.params));
        assert_eq!(serial.slab.offset(index), cooperative.slab.offset(index));
        if a.kind == RecipeKind::Diffuse {
            assert_eq!(a.groups, [4, 2, 1]);
            assert_eq!(b.groups, [32, 16, 1]);
        } else {
            assert_eq!(a.groups, b.groups);
        }
    }
}

#[test]
fn modes_keep_fixed_default_and_maximum_work_abi_and_ready_dfg_cost() {
    let caps = capabilities(Default::default());
    for (width, evaluations, count, slab) in [
        (1024, 92_804_600, 128, 32_768),
        (4096, 195_040_760, 158, 40_448),
    ] {
        let layout = layout(&caps, width);
        for dfg in [true, false] {
            let serial = RecipePlan::new(&layout, &caps, dfg, DEFAULT_MAX_EVALUATIONS).unwrap();
            let cooperative = RecipePlan::new_with_dispatch(
                &layout,
                &caps,
                dfg,
                DEFAULT_MAX_EVALUATIONS,
                DiffuseDispatch::Workgroup64,
            )
            .unwrap();
            same_work(&serial, &cooperative);
            let dfg_saving = usize::from(!dfg) * 2;
            assert_eq!(serial.recipes.len(), count - dfg_saving);
            assert_eq!(serial.slab.bytes, slab - dfg_saving as u64 * 256);
            assert_eq!(
                serial.evaluations,
                evaluations - u64::from(!dfg) * 8_388_608
            );
            let explicit_serial = RecipePlan::new_with_dispatch(
                &layout,
                &caps,
                dfg,
                DEFAULT_MAX_EVALUATIONS,
                DiffuseDispatch::SerialPixels,
            )
            .unwrap();
            assert_eq!(serial.diffuse_dispatch, explicit_serial.diffuse_dispatch);
            assert_eq!(serial.recipes.len(), explicit_serial.recipes.len());
            assert_eq!(serial.evaluations, explicit_serial.evaluations);
            assert_eq!(serial.slab.bytes, explicit_serial.slab.bytes);
            for (a, b) in serial.recipes.iter().zip(&explicit_serial.recipes) {
                assert_eq!(a.kind, b.kind);
                assert_eq!(a.groups, b.groups);
                assert_eq!(a.evaluations, b.evaluations);
                assert_eq!(bytemuck::bytes_of(&a.params), bytemuck::bytes_of(&b.params));
            }
        }
    }
}

#[test]
fn same_requested_low_dispatch_limit_keeps_actual_striping_equal_between_modes() {
    let caps = capabilities(wgpu::Limits {
        max_compute_workgroups_per_dimension: 32,
        max_compute_workgroup_storage_size: 1024,
        ..Default::default()
    });
    let layout = layout(&caps, 4096);
    let serial = RecipePlan::new(&layout, &caps, true, DEFAULT_MAX_EVALUATIONS).unwrap();
    let cooperative = RecipePlan::new_with_dispatch(
        &layout,
        &caps,
        true,
        DEFAULT_MAX_EVALUATIONS,
        DiffuseDispatch::Workgroup64,
    )
    .unwrap();
    same_work(&serial, &cooperative);
    // 限制使其他大阶段增加stripe；不能把常规profile的158写成所有设备常数。
    assert!(serial.recipes.len() > 158);
    assert_eq!(serial.evaluations, 195_040_760);
    for plan in [&serial, &cooperative] {
        assert!(
            plan.recipes
                .iter()
                .all(|r| r.groups.iter().all(|&n| n > 0 && n <= 32))
        );
    }
}

#[test]
fn cooperative_never_adds_storage_buffer_or_logical_allocation_to_small_buffer_profile() {
    let caps = capabilities(wgpu::Limits {
        max_buffer_size: 65_541,
        max_storage_buffers_per_shader_stage: 0,
        max_storage_buffer_binding_size: 16,
        max_compute_workgroup_storage_size: 1024,
        ..Default::default()
    });
    let layout = layout(&caps, 4096);
    assert!(caps.cooperative_diffuse_supported());
    assert_eq!(layout.projection_radiance_bytes, 98_304);
    assert_eq!(layout.projection_directions_bytes, 98_304);
    let serial = RecipePlan::new(&layout, &caps, true, DEFAULT_MAX_EVALUATIONS).unwrap();
    let cooperative = RecipePlan::new_with_dispatch(
        &layout,
        &caps,
        true,
        DEFAULT_MAX_EVALUATIONS,
        DiffuseDispatch::Workgroup64,
    )
    .unwrap();
    same_work(&serial, &cooperative);
    assert_eq!(
        (cooperative.recipes.len(), cooperative.slab.bytes),
        (158, 40_448)
    );
    assert!(cooperative.slab.bytes <= caps.limits.max_buffer_size);
}

#[test]
fn pure_full_hdr_plans_have_identical_capacity_upload_and_refundable_tickets() {
    let assets = [asset()];
    let input = hdr_input(&assets[0]);
    let caps = capabilities(Default::default());
    let mut serial = state(caps.clone(), 8_798_376);
    let mut cooperative = state(caps, 8_798_376);
    serial.test_force_diffuse_workgroup_lanes(1).unwrap();
    cooperative.test_force_diffuse_workgroup_lanes(64).unwrap();
    let a = serial.plan(inputs(&assets, &input)).unwrap();
    let b = cooperative.plan(inputs(&assets, &input)).unwrap();
    same_work(recipes(&a), recipes(&b));
    for plan in [&a, &b] {
        assert_eq!(plan.new_capacity_bytes, 8_798_376);
        assert_eq!(plan.staging_bytes, 838);
        assert_eq!(
            (plan.recipe_count, plan.evaluation_count),
            (128, 92_804_600)
        );
        assert!(plan.cook_required);
    }
    assert_eq!(
        snapshot(&serial)["empty_owners"],
        serde_json::json!([true, true, true, true, true])
    );
    assert_eq!(
        snapshot(&cooperative)["empty_owners"],
        serde_json::json!([true, true, true, true, true])
    );
    assert_eq!(serial.budget.used_bytes(), a.new_capacity_bytes);
    assert_eq!(cooperative.budget.used_bytes(), b.new_capacity_bytes);
    drop((a, b));
    assert_eq!(
        (serial.budget.used_bytes(), cooperative.budget.used_bytes()),
        (0, 0)
    );
}

#[test]
fn both_modes_refuse_original_work_budget_before_any_resource_ticket() {
    let assets = [asset()];
    let input = hdr_input(&assets[0]);
    for lanes in [1, 64] {
        let mut state = state(capabilities(Default::default()), u64::MAX);
        state.test_force_diffuse_workgroup_lanes(lanes).unwrap();
        state.max_evaluations = 92_804_599;
        let before = snapshot(&state);
        assert!(matches!(
            state.plan(inputs(&assets, &input)),
            Err(CanvasRenderError::EnvironmentWorkBudgetExceeded { .. })
        ));
        assert_eq!(snapshot(&state), before);
        assert_eq!(state.budget.used_bytes(), 0);
    }
}
