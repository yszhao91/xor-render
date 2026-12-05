//! 大坐标光照、阴影、原子错误与编码时框架寿命；不逆序提交命令。
use super::*;

#[test]
#[ignore = "真实GPU：point/spot/CSM同域，跨origin旧metadata与ID、重定位/取消恢复/legacy归零和错误原子"]
fn world_lighting_rebase_outputs_and_cancellation_preserve_coordinate_versions() {
    let context = surface::fixture::context(false);
    mode::observe(&context);
    let (local, assets) = lighting::scene();
    let source = support::world(&local, ORIGIN);
    let frame = CanvasWorldFrame::new(ORIGIN, 1e-6).unwrap();
    let requests = support::world_requests(&support::requests(&local), ORIGIN);
    let mut renderer = support::renderer(&context, &assets, lighting::config());
    renderer.set_world_scene(&source, frame).unwrap();
    let actual = support::submit(
        support::encode_world(&mut renderer, &context, &requests, surface::EXTENT).unwrap(),
        &context,
        "e66-lights-actual",
    );
    let reference = lighting::reference(
        &context,
        &assets,
        &source,
        frame,
        &requests,
        "e66-lights-reference",
    );
    evidence::facts("e66-lights-facts", &renderer, &actual);
    evidence::equal(&actual, &reference, "e66-lights");
    assert_eq!(renderer.diagnostics().local_lighting.source_local_lights, 2);
    assert_eq!(
        renderer
            .diagnostics()
            .frame_target_memory
            .shadow_csm_cascade_count,
        2
    );
    assert!(
        renderer
            .diagnostics()
            .frame_target_memory
            .shadow_csm_family_count
            >= 1
    );
    let depths = evidence::shadows(&renderer, &context, "e66-lights-shadow-actual");
    let args = evidence::caster_words(&renderer, &context, "e66-lights-caster-actual");
    let mut shadow_reference = support::renderer(&context, &assets, lighting::config());
    shadow_reference.set_scene(&local);
    let ref_capture = support::submit(
        support::encode_local(&mut shadow_reference, &context, &support::requests(&local)),
        &context,
        "e66-shadow-reference",
    );
    evidence::equal(&actual, &ref_capture, "e66-shadow-reference");
    assert_eq!(
        depths,
        evidence::shadows(&shadow_reference, &context, "e66-lights-shadow-reference")
    );
    assert_eq!(
        args,
        evidence::caster_words(&shadow_reference, &context, "e66-lights-caster-reference")
    );
    // 去除局部灯确实改变实际表面，不能靠相等的暗图证明point/spot坐标正确。
    let mut unlit_local = local.clone();
    unlit_local.lights.truncate(1);
    shadow_reference.set_scene(&unlit_local);
    let without_local = support::submit(
        support::encode_local(
            &mut shadow_reference,
            &context,
            &support::requests(&unlit_local),
        ),
        &context,
        "e66-without-local-lights",
    );
    assert_ne!(
        actual.hdr, without_local.hdr,
        "实际point/spot必须产生可观察照明"
    );
    drop(shadow_reference);

    atomic_refusal(&mut renderer, &context, &source, frame, &requests);
    // A旧编码后安装B新origin，再按A→B提交；旧消费者必须保持A的框架和身份。
    let old_scope = evidence::gpu_scene_scope(&renderer, &context, "e66-rebase-old-gpu-scope");
    let old = support::encode_world(&mut renderer, &context, &requests, surface::EXTENT).unwrap();
    let old_metadata = old.encoded.consumer.copies[0].metadata.clone();
    let old_lookup = renderer
        .scene
        .surface_identity
        .as_ref()
        .unwrap()
        .lookup()
        .clone();
    let rebased =
        CanvasWorldFrame::new([ORIGIN[0] + 1.0, ORIGIN[1] - 0.5, ORIGIN[2]], 1e-6).unwrap();
    renderer.set_world_scene(&source, rebased).unwrap();
    assert!(
        renderer.scene.instance_buffers.scope_reset_pending(),
        "重定位必须冷失效GPU Scene槽scope"
    );
    let next = support::encode_world(&mut renderer, &context, &requests, surface::EXTENT).unwrap();
    assert!(!renderer.scene.instance_buffers.scope_reset_pending());
    let next_metadata = &next.encoded.consumer.copies[0].metadata;
    // 同作者来源目录复用合法：查询ID的票据代次不同于需要失效的GPU场景槽scope。
    assert_eq!(
        old_metadata.identity_generation,
        next_metadata.identity_generation
    );
    assert_ne!(old_metadata.world_frame, next_metadata.world_frame);
    assert_ne!(old_metadata.scene_revision, next_metadata.scene_revision);
    assert!(Arc::ptr_eq(
        &old_lookup,
        renderer.scene.surface_identity.as_ref().unwrap().lookup()
    ));
    let old_capture = support::submit(old, &context, "e66-rebase-old-command");
    evidence::equal(&old_capture, &actual, "e66-rebase-old");
    reconstruction::observe(
        "e66-rebase-old-position",
        &old_capture,
        &source,
        &requests,
        frame,
    );
    assert!(old_capture
        .frame
        .2
        .iter()
        .all(|hit| hit.metadata.world_frame == frame));
    let next_capture = support::submit(next, &context, "e66-rebase-current");
    let next_scope = evidence::gpu_scene_scope(&renderer, &context, "e66-rebase-current-gpu-scope");
    evidence::json(
        "e66-rebase-identity-domains",
        serde_json::json!({
        "old_gpu_scene_scope":old_scope,"current_gpu_scene_scope":next_scope,
        "old_source_identity_generation":old_metadata.identity_generation,
        "current_source_identity_generation":next_capture.frame.1[0].0.identity_generation,
        "old_world_origin":old_metadata.world_frame.origin(),
        "current_world_origin":next_capture.frame.1[0].0.world_frame.origin(),
        "old_scene_revision":old_metadata.scene_revision,
        "current_scene_revision":next_capture.frame.1[0].0.scene_revision,
        "source_lookup":old_lookup.as_ref(),"scope":"GPU场景槽scope失效，作者查询ID目录安全复用"}),
    );
    assert_ne!(old_scope, next_scope, "实际GPU Scene冷作用域必须改变");
    assert_eq!(
        old_lookup.as_ref(),
        renderer
            .scene
            .surface_identity
            .as_ref()
            .unwrap()
            .lookup()
            .as_ref()
    );
    let rebase_reference = lighting::reference(
        &context,
        &assets,
        &source,
        rebased,
        &requests,
        "e66-rebase-reference",
    );
    evidence::facts("e66-rebase-facts", &renderer, &next_capture);
    evidence::equal(&next_capture, &rebase_reference, "e66-rebase-current");
    reconstruction::observe(
        "e66-rebase-current-position",
        &next_capture,
        &source,
        &requests,
        rebased,
    );
    assert!(next_capture
        .frame
        .2
        .iter()
        .all(|hit| hit.metadata.world_frame == rebased));

    // 不读取/不提交取消窗口；随后走真正全帧恢复，不模拟CPU资源重建。
    drop(support::encode_world(&mut renderer, &context, &requests, [100, 50]).unwrap());
    assert!(renderer.upload_pool.scene_recovery_pending());
    let recovered = support::submit(
        support::encode_world(&mut renderer, &context, &requests, surface::EXTENT).unwrap(),
        &context,
        "e66-cancel-recovered",
    );
    evidence::equal(&recovered, &rebase_reference, "e66-recovery");
    reconstruction::observe(
        "e66-cancel-recovered-position",
        &recovered,
        &source,
        &requests,
        rebased,
    );
    assert!(!renderer.upload_pool.scene_recovery_pending());

    renderer.set_scene(&local);
    assert_eq!(renderer.world_frame(), CanvasWorldFrame::default());
    let legacy = support::submit(
        support::encode_local(&mut renderer, &context, &support::requests(&local)),
        &context,
        "e66-legacy-origin-zero",
    );
    evidence::equal(&legacy, &actual, "e66-legacy");
    assert!(legacy
        .frame
        .1
        .iter()
        .all(|(m, _, _, _)| m.world_frame == CanvasWorldFrame::default()));
    renderer.set_world_scene(&source, frame).unwrap();
    let held = support::encode_world(&mut renderer, &context, &requests, surface::EXTENT).unwrap();
    let ledgers = lighting::Ledgers::new(&renderer);
    drop(renderer);
    ledgers.held();
    let final_old = support::submit(held, &context, "e66-final-held-command");
    evidence::equal(&final_old, &actual, "e66-final-held");
    reconstruction::observe(
        "e66-final-held-position",
        &final_old,
        &source,
        &requests,
        frame,
    );
    ledgers.zero();
}

fn atomic_refusal(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    source: &CanvasWorldSceneSnapshot,
    frame: CanvasWorldFrame,
    requests: &[RenderCanvasRequest<f64>],
) {
    let before = renderer.scene_snapshot().clone();
    let revision = renderer.scene_revision();
    let dirty = renderer.scene_dirty;
    let hdr = renderer.scene.targets.as_ref().unwrap().hdr.clone();
    let graph = renderer.scene.graph.clone();
    let ledgers = lighting::Ledgers::new(renderer);
    let bytes = ledgers.used();
    let mut invalid = source.clone();
    invalid.objects.last_mut().unwrap().position[0] = f64::NAN;
    assert!(renderer.set_world_scene(&invalid, frame).is_err());
    assert_eq!(renderer.scene_snapshot(), &before);
    assert_eq!(renderer.world_frame(), frame);
    assert_eq!(renderer.scene_revision(), revision);
    assert_eq!(renderer.scene_dirty, dirty);
    let index = renderer.diagnostics().frame_index;
    let mut invalid_views = requests.to_vec();
    invalid_views
        .last_mut()
        .unwrap()
        .view_camera
        .as_mut()
        .unwrap()
        .camera
        .position[0] = f64::MAX;
    assert!(support::encode_world(renderer, context, &invalid_views, surface::EXTENT).is_err());
    assert_eq!(renderer.diagnostics().frame_index, index);
    assert_eq!(renderer.scene.targets.as_ref().unwrap().hdr, hdr);
    assert_eq!(renderer.scene.graph, graph);
    assert_eq!(ledgers.used(), bytes);
    evidence::json(
        "e66-atomic-refusal",
        serde_json::json!({"world_origin":frame.origin(),
        "scene_revision":revision,"frame_index":index,"eight_ledger_bytes":bytes,
        "bad_source_and_tail_view_rejected_before_scene_or_gpu_commit":true}),
    );
}
