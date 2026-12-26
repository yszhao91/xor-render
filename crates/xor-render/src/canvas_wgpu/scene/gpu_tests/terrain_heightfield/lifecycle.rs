//! 三实际票据与原joint额度；取消会恢复同Actor，不扩大quota或只测CPU模拟。
use super::*;
fn owners(
    r: &WgpuCanvasRenderer,
) -> [(
    wgpu::Buffer,
    crate::canvas_wgpu::resource_budget::ResourceLease,
); 3] {
    r.scene
        .lod
        .as_ref()
        .unwrap()
        .terrain
        .as_ref()
        .unwrap()
        .test_owners()
}
pub(super) fn frames(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
) {
    let owner = owners(actual);
    let budget = actual.scene.lod_budget.clone();
    let before = budget.used_bytes();
    let empty = capture::encode(actual, context, &[]).unwrap();
    assert!(actual.scene.lod_active_views.iter().all(|v| !*v));
    context.submit_frame(empty.frame.finish()).unwrap();
    let current = owners(actual);
    for (a, b) in owner.iter().zip(&current) {
        assert_eq!(a.0, b.0);
        assert!(a.1.same_allocation(&b.1));
    }
    assert_eq!(
        budget.used_bytes(),
        before,
        "NoRender保留三实际地形owner，不能提前退款"
    );
    let pending_a = capture::encode(actual, context, views).unwrap();
    let mut swapped = views.to_vec();
    swapped[0].auxiliary_outputs.object_id = true;
    swapped[1].auxiliary_outputs.object_id = false;
    let pending_b = capture::encode(actual, context, &swapped).unwrap();
    let mut reference = f::renderer(context, scene, assets, fixture::config(false), false);
    // 同时持A/B保旧encoder读者；原封套禁止旧claim在新claim之后提交，按序真实消费。
    let a = capture::submit(pending_a, context, "terrain-submit-A-held");
    let ra = capture::submit(
        capture::encode(&mut reference, context, views).unwrap(),
        context,
        "terrain-submit-A-reference",
    );
    capture::equal_surface(&a, &ra);
    observation::levels(actual, context, "terrain-submit-A-actual", [0, 1, 2, 3]);
    let b = capture::submit(pending_b, context, "terrain-submit-B-held");
    let rb = capture::submit(
        capture::encode(&mut reference, context, &swapped).unwrap(),
        context,
        "terrain-submit-B-reference",
    );
    capture::equal_surface(&b, &rb);
    observation::selection(
        actual,
        context,
        "terrain-submit-B-actual",
        [[0; 4], [0, 1, 2, 3]],
    );
    let cancelled = capture::encode(actual, context, &swapped).unwrap();
    let held = owners(actual);
    drop(cancelled);
    assert!(actual.upload_pool.scene_recovery_pending());
    let recovered = capture::submit(
        capture::encode(actual, context, views).unwrap(),
        context,
        "terrain-cancel-recovered",
    );
    capture::equal_surface(&recovered, &ra);
    let new = owners(actual);
    for (old, new) in held.iter().zip(&new) {
        assert!(!old.1.same_allocation(&new.1));
    }
    assert_eq!(
        new.iter().map(|o| o.0.size()).sum::<u64>(),
        4 * (64 + 64 + 64)
    );
    // 原源仍同版，不因恢复生成新chunk Actor或伪法线。
    assert_eq!(
        actual.scene.mesh.instance_objects,
        vec![Some("terrain-actor".to_owned()); 4]
    );
}
pub(super) fn early_rejection(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
    measured: &WgpuCanvasRenderer,
) {
    let exact = measured.scene.lod_budget.used_bytes();
    assert!(exact > 0);
    let mut quota = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            mesh_lod_budget_bytes: exact - 1,
            ..config
        },
        false,
    );
    let budget = quota.scene.lod_budget.clone();
    let before = budget.used_bytes();
    assert!(matches!(
        capture::encode(&mut quota, context, views),
        Err(crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(budget.used_bytes(), before);
    assert!(quota.scene.lod.is_none());
    assert!(quota.scene.terrain_programs.is_none());
    let first = measured.diagnostics().scene_programs;
    // 无贴图快路径可按额度省略。零额度预检直接读取同一视图真正不可省略的联合需求，
    // 再逐一检查差一条、恰好够用两侧，不能把可选优化也计入必须拒绝的边界。
    let mut probe = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            scene_optional_pipeline_limit: 0,
            ..config
        },
        false,
    );
    let required = match capture::encode(&mut probe, context, views).err() {
        Some(crate::canvas_wgpu::CanvasRenderError::SceneProgramBudgetExceeded {
            prepared_pipelines: 0,
            requested_pipelines,
            max_pipelines: 0,
        }) => requested_pipelines,
        other => panic!("零额度必须返回首帧需求 {other:?}"),
    };
    assert!(required <= first.frame_created_pipelines);
    assert!(required >= 3);
    let mut pso = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            scene_optional_pipeline_limit: required - 1,
            ..config
        },
        false,
    );
    let error = capture::encode(&mut pso, context, views).err();
    assert!(
        matches!(
            error,
            Some(crate::canvas_wgpu::CanvasRenderError::SceneProgramBudgetExceeded {
                prepared_pipelines, requested_pipelines, max_pipelines
            }) if prepared_pipelines + requested_pipelines == required && max_pipelines == required - 1
        ),
        "冷启动可选管线诊断 {first:?}，拒绝结果 {error:?}"
    );
    assert!(pso.scene.terrain_programs.is_none());
    assert_eq!(pso.scene.lod_budget.used_bytes(), 0);
    pso.scene.config.scene_optional_pipeline_limit = required;
    let exact_frame = capture::encode(&mut pso, context, views).unwrap();
    capture::submit(exact_frame, context, "heightfield-exact-pipelines");
    assert!(pso.scene.terrain_programs.is_some());
    assert_eq!(
        pso.diagnostics().scene_programs.frame_created_pipelines,
        required
    );
}
pub(super) fn last_owner(actual: WgpuCanvasRenderer, context: &Arc<xor_gpu::GpuContext>) {
    let held = owners(&actual);
    let budget = actual.scene.lod_budget.clone();
    let bytes = held.iter().map(|o| o.0.size()).sum::<u64>();
    for (buffer, lease) in &held {
        assert_eq!(buffer.size(), lease.bytes());
    }
    drop(actual);
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    assert_eq!(
        budget.used_bytes(),
        bytes,
        "最后只有三实际地形observer票据，不保虚假renderer mirror"
    );
    drop(held);
    assert_eq!(budget.used_bytes(), 0, "最后地形owner精确退款");
}
