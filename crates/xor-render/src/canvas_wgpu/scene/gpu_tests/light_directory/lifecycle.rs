//! 目录slab不可变、灯行Copy沿原journal；延迟/取消/NoRender及原预算均由真实封套验证。
use super::*;
use crate::canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError};
const LIMIT: u64 = 64 * 1024 * 1024;
pub(super) fn versions(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (mut scene, assets) = fixture::data(payload, 1025, false);
    let requests = fixture::requests(&scene);
    let mut renderer = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        0,
        SceneMsaaMode::Disabled,
        LIMIT,
    );
    let original =
        capture::encode(&mut renderer, context, &requests).submit(context, "e76-history-S");
    let ledger = renderer.scene.local_lighting.budget.clone();
    let slab = renderer.scene.local_lighting.views[0]
        .directory
        .as_ref()
        .unwrap()
        .leases[1]
        .clone();
    scene.lights[1024].color = [1., 0.1, 0.1];
    renderer.set_scene(&scene);
    let a = capture::encode(&mut renderer, context, &requests);
    let scene_a = scene.clone();
    assert!(slab.same_allocation(
        &renderer.scene.local_lighting.views[0]
            .directory
            .as_ref()
            .unwrap()
            .leases[1]
    ));
    scene.lights[1024].color = [0.1, 1., 0.1];
    renderer.set_scene(&scene);
    let b = capture::encode(&mut renderer, context, &requests);
    let scene_b = scene.clone();
    let actual_a = a.submit(context, "e76-late-A");
    let actual_b = b.submit(context, "e76-late-B");
    for (label, snapshot, actual) in [
        ("e76-late-A-reference", scene_a, actual_a),
        ("e76-late-B-reference", scene_b, actual_b),
    ] {
        let mut old = fixture::renderer(
            context,
            &snapshot,
            &assets,
            SpecularAaMode::Disabled,
            0,
            SceneMsaaMode::Disabled,
            fixture::baseline_limit(1025, 1),
        );
        assert_eq!(
            actual,
            capture::encode(&mut old, context, &requests).submit(context, label)
        );
    }
    scene.lights[1024].color = [0.1, 0.1, 1.];
    renderer.set_scene(&scene);
    let cancel = capture::encode(&mut renderer, context, &requests);
    // B先编码，再取消A：普通行重放必须保B自己的最终值，slab仍同版本。
    scene.lights[1024].color = [0.9, 0.5, 0.1];
    renderer.set_scene(&scene);
    let after = capture::encode(&mut renderer, context, &requests);
    drop(cancel);
    let actual = after.submit(context, "e76-cancel-A-submit-B");
    let mut baseline = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        0,
        SceneMsaaMode::Disabled,
        fixture::baseline_limit(1025, 1),
    );
    assert_eq!(
        actual,
        capture::encode(&mut baseline, context, &requests)
            .submit(context, "e76-cancel-B-reference")
    );
    assert_ne!(actual.hdr, original.hdr);
    let held = owners(&renderer);
    let previous_lighting = renderer.diagnostics().local_lighting;
    let previous_frame = renderer.diagnostics().frame_index;
    let previous_work = renderer.diagnostics().work;
    let empty = capture::encode(&mut renderer, context, &[]);
    context.submit_frame(empty.commands).unwrap();
    super::super::target_budget::support::wait(context.device());
    let diagnostics = renderer.diagnostics();
    let lighting = diagnostics.local_lighting;
    assert_eq!(lighting, renderer.scene.local_lighting.stats);
    assert_eq!(lighting.compute_dispatches, 0);
    assert_eq!(lighting.bind_groups_created, 0);
    assert_eq!(lighting.uploaded_light_bytes, 0);
    assert_eq!(lighting.directory_views, 0);
    assert_eq!(lighting.directory_scratch_bytes, 0);
    assert_eq!(lighting.directory_uniform_bytes, 0);
    assert_eq!(lighting.tile_mask_capacity_bytes, 0);
    assert_eq!(
        lighting.source_local_lights,
        previous_lighting.source_local_lights
    );
    assert_eq!(
        lighting.uniform_local_lights,
        previous_lighting.uniform_local_lights
    );
    assert_eq!(
        lighting.light_table_capacity_bytes,
        previous_lighting.light_table_capacity_bytes
    );
    assert_eq!(
        lighting.tracked_current_capacity_bytes,
        lighting.light_table_capacity_bytes
    );
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    // 原全局诊断仍是最后Render历史；本空帧不进入Pass循环或推进render索引。
    assert_eq!(diagnostics.frame_index, previous_frame);
    assert_eq!(diagnostics.work, previous_work);
    assert!(renderer.scene.local_lighting.views.is_empty());
    assert!(ledger.used_bytes() >= unique_bytes(&held));
    let restored =
        capture::encode(&mut renderer, context, &requests).submit(context, "e76-norender-next");
    assert_eq!(restored, actual);
    let cold = renderer.scene.local_lighting.views[0]
        .directory
        .as_ref()
        .unwrap()
        .leases[1]
        .clone();
    drop(capture::encode(&mut renderer, context, &[]));
    let no_render_cancelled = capture::encode(&mut renderer, context, &requests)
        .submit(context, "e76-norender-cancel-recovery");
    assert_eq!(no_render_cancelled, actual);
    drop(capture::encode(&mut renderer, context, &requests));
    let restored = capture::encode(&mut renderer, context, &requests)
        .submit(context, "e76-full-cancel-recovery");
    assert_eq!(restored, actual);
    assert!(!cold.same_allocation(
        &renderer.scene.local_lighting.views[0]
            .directory
            .as_ref()
            .unwrap()
            .leases[1]
    ));
    drop((cold, slab, baseline));
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(
        ledger.used_bytes(),
        unique_bytes(&held),
        "仅真实旧Buffer/票据observer仍收费"
    );
    let (scratch_buffer, scratch) = held[3].clone();
    let (uniform_buffer, uniform) = held[4].clone();
    assert_eq!(scratch.bytes(), held[3].0.size());
    assert_eq!(uniform.bytes(), held[4].0.size());
    drop(held);
    assert_eq!(ledger.used_bytes(), scratch.bytes() + uniform.bytes());
    let uniform_bytes = uniform.bytes();
    drop((scratch_buffer, scratch));
    assert_eq!(ledger.used_bytes(), uniform_bytes);
    drop((uniform_buffer, uniform));
    assert_eq!(ledger.used_bytes(), 0);
    program_fallback(context, payload);
    budget_atomic(context, payload);
}
fn owners(renderer: &WgpuCanvasRenderer) -> Vec<(wgpu::Buffer, ResourceLease)> {
    let view = &renderer.scene.local_lighting.views[0];
    let mut result = view.test_resources().to_vec();
    let directory = view.directory.as_ref().unwrap();
    result.push((directory.scratch.clone(), directory.leases[0].clone()));
    result.push((directory.uniform.clone(), directory.leases[1].clone()));
    result
}
fn unique_bytes(owners: &[(wgpu::Buffer, ResourceLease)]) -> u64 {
    owners
        .iter()
        .enumerate()
        .filter(|(i, (_, lease))| {
            !owners[..*i]
                .iter()
                .any(|(_, old)| old.same_allocation(lease))
        })
        .map(|(_, (buffer, lease))| {
            assert_eq!(buffer.size(), lease.bytes());
            buffer.size()
        })
        .sum()
}
fn program_fallback(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = fixture::data(payload, 33, false);
    let mut requests = fixture::requests(&scene);
    requests[0].auxiliary_outputs = Default::default();
    let mut old = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        0,
        SceneMsaaMode::Disabled,
        fixture::baseline_limit(33, 1),
    );
    let config = ProductionRendererConfig {
        scene_optional_pipeline_limit: 3,
        // 此段单独验证PSO门；使用原默认灯内存容纳取消恢复的旧读者和新版本。
        // 仅够一帧的内存早拒绝仍由下方budget_atomic独立严格验证。
        local_lighting_budget_bytes: LIMIT,
        ..old.scene.config
    };
    let mut fallback = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    fallback.set_assets(&assets);
    fallback.set_scene(&scene);
    fallback.set_display_style(CanvasDisplayStyle::Shaded);
    fallback.set_gizmo_mode(CanvasGizmoMode::Hidden);
    let reference =
        capture::encode(&mut old, context, &requests).submit(context, "e76-PSO-baseline");
    let actual =
        capture::encode(&mut fallback, context, &requests).submit(context, "e76-PSO3-fallback");
    assert_eq!(actual, reference);
    inspection::graph(&fallback, false);
    assert!(fallback.scene.local_lighting.directory_program.is_none());
    assert_eq!(fallback.diagnostics().local_lighting.compute_dispatches, 1);
    assert_eq!(
        fallback
            .diagnostics()
            .scene_programs
            .frame_created_pipelines,
        0
    );
    // 全取消恢复也不得把内部优化当必需项拒绝合法三PSO配置。
    drop(capture::encode(&mut fallback, context, &requests));
    assert_eq!(
        capture::encode(&mut fallback, context, &requests).submit(context, "e76-PSO3-recovery"),
        reference
    );
}
fn budget_atomic(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (mut scene, assets) = fixture::data(payload, 33, false);
    let requests = fixture::requests(&scene);
    let quota = fixture::baseline_limit(33, 1);
    let mut renderer = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        0,
        SceneMsaaMode::Disabled,
        quota,
    );
    capture::encode(&mut renderer, context, &requests).submit(context, "e76-smallbudget-old");
    let table = (
        renderer.scene.local_lighting.table.buffer.clone(),
        renderer.scene.local_lighting.table.lease.clone(),
    );
    let rows = renderer.scene.local_lighting.table.rows.clone();
    let ledger = renderer.scene.local_lighting.budget.clone();
    let before = ledger.used_bytes();
    scene.lights = fixture::data(payload, 1025, false).0.lights;
    renderer.set_scene(&scene);
    assert!(matches!(
        capture::try_encode(&mut renderer, context, &requests),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(renderer.scene.local_lighting.table.buffer, table.0);
    assert_eq!(renderer.scene.local_lighting.table.rows, rows);
    assert_eq!(ledger.used_bytes(), before);
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(ledger.used_bytes(), table.1.bytes());
    drop(table);
    assert_eq!(ledger.used_bytes(), 0);
}
