//! 原同事务银行COW/扩容/额度拒绝：旧GPU编码仍读旧值，最后读者释放才退款。
use super::*;

#[test]
#[ignore = "真实GPU：命名参数值变不重PSO、COW扩容旧编码、预算失败原子回滚和最后退款"]
fn typed_python_gpu_named_parameters_keep_old_readers_and_recover_budget_failure() {
    let context = base::context(false);
    let mut f = fixture();
    let mut renderer = super::super::fixture::renderer(
        &context,
        0,
        SceneMsaaMode::Disabled,
        64,
        &f.actual,
        &f.assets,
    );
    let baseline = super::super::fixture::draw(
        &mut renderer,
        &context,
        &f.actual,
        "typed-python-named-life-first",
    );
    let reference = super::super::fixture::reference(
        &context,
        &f.reference,
        &f.assets,
        SceneMsaaMode::Disabled,
        "typed-python-named-life-first-builtin",
    );
    capture::equal_surface(&baseline, &reference);
    let pipeline_counter = renderer.scene.pipelines.author_programs.counter.clone();
    let live = pipeline_counter.live();
    assert!(live > 0);
    let digest = super::super::fixture::digest(&renderer);
    let ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let old_owner = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_named_bank_owner()
        .unwrap();
    let old = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&f.actual),
    )
    .unwrap();
    // 只改当前Ready中的override，不改变声明、默认、程序源或digest；第三实例令银行真实扩容。
    fixture::change_gain(&mut f, 1.0, 1.3125);
    fixture::expand(&mut f);
    renderer.set_assets(&f.assets);
    renderer.set_scene(&f.actual);
    let updated = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&f.actual),
    )
    .unwrap();
    let new_owner = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_named_bank_owner()
        .unwrap();
    assert_ne!(old_owner.0, new_owner.0);
    assert!(!old_owner.1.same_allocation(&new_owner.1));
    assert!(
        new_owner.1.bytes() > old_owner.1.bytes(),
        "第三不同实例必须扩容真实银行"
    );
    assert_eq!(super::super::fixture::digest(&renderer), digest);
    assert_eq!(
        renderer
            .diagnostics()
            .scene_programs
            .frame_created_pipelines,
        0
    );
    assert_eq!(pipeline_counter.live(), live);
    assert_eq!(
        f.assets
            .materials
            .last()
            .unwrap()
            .program
            .as_ref()
            .unwrap()
            .digest(),
        f.program.digest()
    );
    let after_update = ledger.used_bytes();
    assert!(after_update >= old_owner.1.bytes() + new_owner.1.bytes());
    capture::equal_surface(
        &capture::submit(old, &context, "typed-python-named-life-old-reader"),
        &baseline,
    );
    let observed = capture::submit(updated, &context, "typed-python-named-life-expanded");
    let expected = super::super::fixture::reference(
        &context,
        &f.reference,
        &f.assets,
        SceneMsaaMode::Disabled,
        "typed-python-named-life-expanded-builtin",
    );
    capture::equal_surface(&observed, &expected);
    support::visible(&observed, 3);
    // 先完成原退役泵；否则下一次encode可释放已完成的旧表，让“占满”夹具重新出现额度。
    let retired = super::super::fixture::draw(
        &mut renderer,
        &context,
        &f.actual,
        "typed-python-named-life-retired",
    );
    capture::equal_surface(&retired, &expected);
    let settled_bytes = ledger.used_bytes();
    // 占满原共享逻辑账本的剩余额度；不分配假GPU资源、不另造预算管理器。
    let reservation = ledger
        .reserve(ledger.limit_bytes() - ledger.used_bytes())
        .unwrap();
    fixture::change_gain(&mut f, 0.25, 0.5625);
    renderer.set_assets(&f.assets);
    renderer.set_scene(&f.actual);
    let failed = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&f.actual),
    );
    let failure = failed.as_ref().err().map(|error| format!("{error:?}"));
    fact(
        "typed-python-named-life-budget-attempt",
        serde_json::json!({
            "error":failure,"used_before_reservation":settled_bytes,"used_after_attempt":ledger.used_bytes(),
            "limit":ledger.limit_bytes(),"bank_before":new_owner.1.id(),
        }),
    );
    assert!(
        matches!(
            failed,
            Err(crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded { .. })
        ),
        "必须是原共享资源额度拒绝，不能把未知失败算作预算覆盖；真实错误：{failure:?}"
    );
    let retained = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_named_bank_owner()
        .unwrap();
    assert_eq!(retained.0, new_owner.0);
    assert!(retained.1.same_allocation(&new_owner.1));
    assert_eq!(super::super::fixture::digest(&renderer), digest);
    assert_eq!(
        ledger.used_bytes(),
        ledger.limit_bytes(),
        "失败预留不得泄漏或提前退款"
    );
    drop(reservation);
    let recovered = super::super::fixture::draw(
        &mut renderer,
        &context,
        &f.actual,
        "typed-python-named-life-recovered",
    );
    let expected = super::super::fixture::reference(
        &context,
        &f.reference,
        &f.assets,
        SceneMsaaMode::Disabled,
        "typed-python-named-life-recovered-builtin",
    );
    capture::equal_surface(&recovered, &expected);
    support::visible(&recovered, 3);
    assert_eq!(
        renderer
            .diagnostics()
            .scene_programs
            .frame_created_pipelines,
        0
    );
    assert_eq!(pipeline_counter.live(), live);
    fact(
        "typed-python-named-life-facts",
        serde_json::json!({
            "program_digest":f.program.digest(),"directory_unchanged":true,"created_on_value_change":0,
            "old_bank_bytes":old_owner.1.bytes(),"expanded_bank_bytes":new_owner.1.bytes(),
            "charged_with_both_owners":after_update,"budget_rejected":true,"recovered":true,
            "visible_ids":3,"diagnostics":renderer.diagnostics(),
        }),
    );
    drop(retained);
    drop(old_owner);
    drop(new_owner);
    let pending = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&f.actual),
    )
    .unwrap();
    drop(renderer);
    assert!(ledger.used_bytes() > 0);
    assert!(pipeline_counter.live() > 0);
    let final_image = capture::submit(pending, &context, "typed-python-named-life-renderer-drop");
    capture::equal_surface(&final_image, &expected);
    assert_eq!(pipeline_counter.live(), 0);
    assert_eq!(
        ledger.used_bytes(),
        0,
        "最后真实GPU读者完成后同一场景账本必须全退"
    );
    fact(
        "typed-python-named-life-final-refund",
        serde_json::json!({"scene_table_bytes":ledger.used_bytes(),"author_pipelines":pipeline_counter.live()}),
    );
}
