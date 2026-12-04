//! 固定程序复用与各版七资源独立；实际命令按原宿主编码顺序提交。
use super::*;

pub(super) fn verify(
    mut renderer: WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    baseline: f::Capture,
    label: &str,
) {
    fixture::settle(&mut renderer, ctx);
    let programs = programs::Programs::actual(&renderer, ctx);
    let weak = programs.weak_caster();
    let old = owners::Casters::new(&renderer);
    let before = old.read(ctx, &format!("{label}-seven-old-before"));
    let old_pending = f::encode(&mut renderer, ctx, &f::requests(source)).unwrap();
    let next = fixture::cow(source);
    renderer.set_scene(&next);
    let replacement = f::encode(&mut renderer, ctx, &f::requests(&next)).unwrap();
    programs.same(&renderer);
    old.replaced(&renderer);
    // B已编码安装新owner，仍严格按A→B提交；不冒称任意逆序场景快照。
    let old_image = old_pending.submit(ctx);
    assert_eq!(old_image.output, baseline.output);
    assert_eq!(old_image.hdr, baseline.hdr);
    let image = replacement.submit(ctx);
    let after = old.read(ctx, &format!("{label}-seven-old-after"));
    assert_eq!(before, after, "旧资源全七原字节不能被新版本Compute覆盖");
    evidence::reference(
        ctx,
        &next,
        assets,
        config,
        (&renderer, &image),
        &format!("{label}-cow"),
        false,
    );
    f::json(
        &format!("{label}-cow-identity"),
        serde_json::json!({"same_actual_program":true,
        "old_seven_bytes":old.bytes(),"old_and_new_buffers_distinct":true,
        "retained_visibility_bytes":renderer.scene.visibility_memory().retained_capacity_bytes,
        "claim":"真实Arc/4Compute/6Raster/2BGL逐句柄断言；Buffer及票据逐版本不同"}),
    );
    drop(old);
    no_render(&mut renderer, ctx, &next, &programs, label);
    let final_reference = cancel(&mut renderer, ctx, &next, assets, config, &programs, label);
    programs.same(&renderer);
    drop(programs);
    fixture::settle(&mut renderer, ctx);
    let accounts = owners::Ledgers::new(&renderer);
    let final_resources = owners::Casters::new(&renderer);
    let final_pending = f::encode(&mut renderer, ctx, &f::requests(&next)).unwrap();
    let seven_bytes = final_resources.bytes();
    drop(renderer);
    accounts.save(&format!("{label}-old-command-held"));
    accounts.held(seven_bytes);
    // wgpu命令tracker持真实PSO；不要求Rust bundle Weak必须代表native句柄寿命。
    f::json(
        &format!("{label}-bundle-lifetime"),
        serde_json::json!({
        "rust_bundle_alive_after_renderer_drop":weak.upgrade().is_some(),
        "claim":"Weak仅是bundle owner；真实PSO/资源命令寿命用下方实际submit严格图像证明"}),
    );
    let final_image = final_pending.submit(ctx);
    assert_eq!(final_image.output, final_reference.output);
    assert_eq!(final_image.hdr, final_reference.hdr);
    assert!(
        accounts.used()[3] >= seven_bytes,
        "成对强owner退出前不可提前退款"
    );
    drop(final_resources);
    super::super::target_budget::support::wait(ctx.device());
    accounts.save(&format!("{label}-final-eight-ledgers-zero"));
    accounts.zero();
    assert!(weak.upgrade().is_none(), "最后Rust程序owner退出");
}

fn no_render(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    programs: &programs::Programs,
    label: &str,
) {
    fixture::settle(renderer, ctx);
    let old = owners::Casters::new(renderer);
    let frame = renderer.diagnostics().frame_index;
    let work = renderer.diagnostics().work;
    fixture::no_render(renderer, ctx);
    programs.same(renderer);
    assert!(!renderer.scene.shadow_casters_active && renderer.scene.shadow_casters.is_none());
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    assert_eq!(renderer.diagnostics().frame_index, frame);
    assert_eq!(
        renderer.diagnostics().work,
        work,
        "NoRender诊断保留最近真实Render，不误要求0"
    );
    let image = f::draw(renderer, ctx, &f::requests(source));
    old.replaced(renderer);
    programs.same(renderer);
    assert!(!image.hdr.is_empty());
    f::json(
        &format!("{label}-no-render"),
        serde_json::json!({"render_index_unchanged":true,
        "no_render_pure_read_tickets":0,"new_render_seven_distinct":true,"same_actual_program":true,
        "boundary":"NoRender不创建/读程序资源；work是最后Render历史"}),
    );
}

fn cancel(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    programs: &programs::Programs,
    label: &str,
) -> f::Capture {
    fixture::settle(renderer, ctx);
    // 强制结构replacement，但恢复目标仍是同source；旧票据不得与新七资源共享。
    let mut changed = source.clone();
    changed.objects.last_mut().unwrap().shape = CanvasSceneShape::Sphere;
    renderer.set_scene(&changed);
    let canceled = f::encode(renderer, ctx, &f::requests(&changed)).unwrap();
    let canceled_owners = owners::Casters::new(renderer);
    programs.same(renderer);
    // 这一区间不回读、不提交；Drop真正生产Pending触发全取消恢复。
    drop(canceled);
    assert!(renderer.upload_pool.scene_recovery_pending());
    renderer.set_scene(source);
    let (recovered, cpu_ns) = evidence::draw_timed(renderer, ctx, source);
    assert!(!renderer.upload_pool.scene_recovery_pending());
    canceled_owners.replaced(renderer);
    programs.same(renderer);
    f::json(
        &format!("{label}-actual-cancel-recovery"),
        serde_json::json!({"recovery_encode_cpu_ns":cpu_ns,
        "same_actual_program":true,"canceled_seven_bytes":canceled_owners.bytes(),
        "new_seven_distinct":true,"pending_after_recovery":renderer.upload_pool.scene_recovery_pending(),
        "boundary":"取消窗口无隐式submit/readback；不是作者Shader热重载"}),
    );
    evidence::reference(
        ctx,
        source,
        assets,
        config,
        (renderer, &recovered),
        &format!("{label}-recovery"),
        false,
    )
}
