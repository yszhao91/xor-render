//! groups31仍按原Serial完整工作/164条recipe运行，不能借生产策略绕过工作和资源准入。
use super::*;

#[test]
#[ignore = "真实GPU：R20低cap旧串行164recipe/3M工作拒绝、容量差1B和精确准入"]
fn low_cap_serial_keeps_full_work_and_multi_recipe_budget_contracts() {
    let limits = wgpu::Limits {
        max_compute_workgroups_per_dimension: 31,
        ..Default::default()
    };
    let (device, queue) = device_with_limits(false, Some(limits.clone()));
    assert_eq!(device.limits(), limits);
    assert_eq!(device.limits().min_uniform_buffer_offset_alignment, 256);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([0.25, 2.0, 10.0]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    let mut config = support::config();
    config.environment_max_evaluations = 3_000_000;
    let mut preview = scene.clone();
    preview.environment = Default::default();
    let mut renderer = support::renderer_unforced(&device, &preview, &assets, config);
    let old_image = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    drop(renderer.upload_pool.begin(&device).unwrap());
    renderer.set_scene(&scene);
    // 先有真实旧Preview/Group2和CPU缓存，再拒绝HDR，不能只观察空renderer。
    let old_bank = renderer.scene.environment.test_bank().unwrap();
    let (old_group, old_leases) = renderer.scene.test_lighting_binding_resources();
    let before = renderer.scene.environment.stats();
    let old_diagnostics = renderer.diagnostics().clone();
    assert!(old_diagnostics
        .passes
        .contains(&crate::production::ProductionPass::HdrForward));
    let old_scene = renderer.scene_snapshot.clone();
    let old_revision = renderer.scene_revision;
    let old_indices = renderer.object_indices.clone();
    let old_pending = renderer.pending_instances.clone();
    let old_dirty = dirty(&renderer);
    let old_budgets = budgets(&renderer);
    let old_cache = cache(&renderer, &scene);
    assert!(old_cache.is_some());
    for attempt in 0..2 {
        let error = reject(&mut renderer, &device, &queue);
        let required = match error {
            CanvasRenderError::EnvironmentWorkBudgetExceeded { required, max } => {
                assert_eq!(max, 3_000_000);
                assert!(required > max);
                required
            }
            other => panic!("预期纯工作计划拒绝，实际={other:?}"),
        };
        assert_eq!(renderer.scene.environment.stats(), before);
        assert_eq!(renderer.diagnostics(), &old_diagnostics);
        assert_eq!(renderer.scene_snapshot, old_scene);
        assert_eq!(renderer.scene_revision, old_revision);
        assert_eq!(renderer.object_indices, old_indices);
        assert_eq!(renderer.pending_instances, old_pending);
        assert_eq!(dirty(&renderer), old_dirty);
        assert_eq!(budgets(&renderer), old_budgets);
        assert_eq!(cache(&renderer, &scene), old_cache);
        let bank = renderer.scene.environment.test_bank().unwrap();
        assert!(old_bank.same_resources(&bank));
        let (group, leases) = renderer.scene.test_lighting_binding_resources();
        assert_eq!(old_group, group);
        assert_eq!(old_leases.len(), leases.len());
        for (old, current) in old_leases.iter().zip(&leases) {
            assert!(old.same_allocation(current));
        }
        assert!(renderer.scene.environment.test_outputs().is_none());
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
        support::save_report(
            &format!("e20-policy-dispatch31-work-reject-{attempt}"),
            serde_json::json!({
                "actual_device_limits":format!("{:?}", device.limits()),"required":required,"max":3_000_000,
                "before":before,"after":renderer.scene.environment.stats(),"old_diagnostics":old_diagnostics,
                "expected_production_lanes":1,"new_GPU_environment_created":false,"force_used":false,
                "old_initialized_bank_and_Group2_unchanged":true,"old_passes":old_diagnostics.passes,
            }),
        );
    }
    renderer.set_scene(&preview);
    let retry = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    let mut reference = support::renderer_unforced(&device, &preview, &assets, config);
    let expected = support::frame::encode(&mut reference, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    support::save_frame("e20-policy-dispatch31-work-old-preview", &old_image);
    support::save_frame("e20-policy-dispatch31-work-retry-preview", &retry);
    support::save_frame("e20-policy-dispatch31-work-preview-reference", &expected);
    assert_eq!(old_image, retry);
    assert_eq!(retry, expected);
    drop(reference);
    drop((old_group, old_leases, old_bank));
    drop(renderer);

    // 固定像素/格式独立求容量；低dispatch的额外36条命令只增加64B参数的256B间距。
    let cube = (0..=8)
        .map(|m| u64::from(256_u32 >> m).pow(2) * 6 * 8)
        .sum::<u64>();
    let required = 8_u64 * 4 * 8
        + cube
        + 2 * 32_u64 * 32 * 6 * 16
        + 32 * 32 * 6 * 8
        + cube
        + 128 * 128 * 8
        + 64
        + 164 * 256
        + 120;
    assert_eq!(required, 8_807_832);
    config.environment_max_evaluations = 92_804_600;
    for limit in [required - 1, required] {
        config.environment_budget_bytes = limit;
        let mut renderer = support::renderer_unforced(&device, &scene, &assets, config);
        let account = renderer.scene.environment.test_budget();
        if limit < required {
            let old_diagnostics = renderer.diagnostics().clone();
            let old_dirty = dirty(&renderer);
            let error = reject(&mut renderer, &device, &queue);
            assert!(matches!(
                error,
                CanvasRenderError::GpuResourceBudgetExceeded {
                    resource: "环境照明资源",
                    ..
                }
            ));
            assert_eq!(account.used_bytes(), 0);
            assert!(renderer.scene.environment.test_bank().is_none());
            assert!(renderer.scene.environment.test_outputs().is_none());
            assert_eq!(renderer.diagnostics(), &old_diagnostics);
            assert_eq!(dirty(&renderer), old_dirty);
            assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
            support::save_report(
                "e20-policy-dispatch31-capacity-reject",
                serde_json::json!({
                    "required":required,"limit":limit,"environment_used":account.used_bytes(),
                    "recipe_count_contract":164,"evaluation_contract":92_804_600,"force_used":false,
                }),
            );
            continue;
        }
        let pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        mode(&renderer, 1);
        let cold = renderer.diagnostics().environment.clone();
        assert_eq!(cold.recipe_count, 164);
        assert_eq!(cold.evaluation_count, 92_804_600);
        assert_eq!(account.used_bytes(), required);
        let actual = pending.submit(&device, &queue);
        state::settle(&mut renderer, &device, &queue);
        mode(&renderer, 1);
        assert_eq!(account.used_bytes(), 4_374_576 + 120);
        let mut reference = forced(&device, &scene, &assets, config, 1);
        let expected = support::frame::encode(&mut reference, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        support::save_frame("e20-policy-dispatch31-exact-capacity", &actual);
        support::save_frame("e20-policy-dispatch31-exact-reference", &expected);
        assert_eq!(actual, expected);
        let stable = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        mode(&renderer, 1);
        assert_eq!(actual, stable);
        assert!(!renderer.diagnostics().environment.cook_required);
        assert_eq!(renderer.diagnostics().environment.source_uploaded_bytes, 0);
        support::save_report(
            "e20-policy-dispatch31-budget-pass",
            serde_json::json!({
                "actual_device_limits":format!("{:?}", device.limits()),"cold":cold,
                "ready":renderer.diagnostics().environment,"required":required,"force_used":false,
                "explicit_reference_lanes":1,"logical_capacity_not_vram":true,
            }),
        );
        drop(reference);
        drop(renderer);
        assert_eq!(account.used_bytes(), 0);
    }
}

fn reject(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> CanvasRenderError {
    match support::frame::encode(renderer, device, queue, [64, 64]) {
        Err(error) => error,
        Ok(_) => panic!("工作/资源拒绝须在任何环境commit之前"),
    }
}

fn dirty(renderer: &WgpuCanvasRenderer) -> [bool; 6] {
    [
        renderer.scene_dirty,
        renderer.lighting_dirty,
        renderer.assets_dirty,
        renderer.environment_source_dirty,
        renderer.environment_params_dirty,
        renderer.scene.environment.authoritative_rebuild_required(),
    ]
}

fn budgets(renderer: &WgpuCanvasRenderer) -> [u64; 4] {
    [
        renderer.scene.environment.test_budget().used_bytes(),
        renderer.scene.target_budget.used_bytes(),
        renderer.scene.resident_texture_budget.used_bytes(),
        renderer.scene.local_lighting.budget.used_bytes(),
    ]
}

fn cache(renderer: &WgpuCanvasRenderer, scene: &CanvasSceneSnapshot) -> Option<[usize; 3]> {
    renderer
        .scene
        .instance_cache
        .plan(scene, renderer.gizmo_mode)
        .map(|plan| {
            [
                plan.writes.len(),
                plan.materials.len(),
                plan.transforms.len(),
            ]
        })
}
