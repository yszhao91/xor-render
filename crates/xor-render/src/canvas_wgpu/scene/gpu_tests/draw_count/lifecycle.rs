//! 两producer原账本的COW/旧命令/NoRender/真正取消与最终退款，一个合并合同。
use super::{fixture as f, lifecycle_support as s, observation as o, *};

#[test]
#[ignore = "真实GPU：Count七Buffer整批额度拒绝、旧命令费用/NoRender无读写、全取消恢复和最后退款"]
fn gpu_draw_count_admission_old_commands_and_cancel_recovery_keep_leases() {
    let context = f::context();
    let (initial, assets) = data::scene();
    for lod in [false, true] {
        let prefix = if lod {
            "e59-lifecycle-lod"
        } else {
            "e59-lifecycle-visible"
        };
        let mut scene = initial.clone();
        let config = f::config(lod, false);
        let mut actual = f::renderer(&context, &scene, &assets, config, false);
        let views = data::views(&scene, [3, 3]);
        let baseline = f::draw(&mut actual, &context, &views);
        super::lifecycle_budget::verify(
            &context,
            &scene,
            &assets,
            &actual,
            &format!("{prefix}-admission"),
        );
        let old = o::Owners::new(&actual);
        let old_args = f::words(
            &context,
            &old.source.0,
            &format!("{prefix}-cow-args-before"),
        );
        let old_count = old.read_count(&context, &format!("{prefix}-cow-count-before"));
        let old_pending = f::encode(&mut actual, &context, &views).unwrap();
        old.same(&actual);
        // 新logical owner但相同author coarse几何；旧raw/Count/commands仍持原收费，不抵扣旧fee。
        let mut extra = scene.objects[0].clone();
        extra.id = "count-cow-added".into();
        extra.position = [0.3, 0.8, 0.0];
        scene.objects.push(extra);
        actual.set_scene(&scene);
        let current_pending =
            f::encode(&mut actual, &context, &data::views(&scene, [3, 3])).unwrap();
        old.replaced(&actual);
        // 新owner已安装且旧命令仍活；同renderer须遵循宿主合同按编码顺序提交。
        f::equal(
            &format!("{prefix}-cow-old-command"),
            &old_pending.submit(&context),
            &baseline,
        );
        let current = current_pending.submit(&context);
        let mut fixed = f::renderer(&context, &scene, &assets, config, true);
        let reference = f::draw(&mut fixed, &context, &data::views(&scene, [3, 3]));
        f::equal(&format!("{prefix}-cow-current"), &current, &reference);
        assert_eq!(
            f::words(&context, &old.source.0, &format!("{prefix}-cow-args-after")),
            old_args
        );
        assert_eq!(
            old.read_count(&context, &format!("{prefix}-cow-count-after")),
            old_count
        );
        drop(old);
        no_render(&mut actual, &context, prefix);
        super::selection_scope::verify(&mut actual, &context, &mut scene, &assets, prefix);
        let final_reference = super::lifecycle_recovery::verify(
            &mut actual,
            &context,
            &mut scene,
            &assets,
            &format!("{prefix}-cancel-recovery"),
        );
        s::settle(&mut actual, &context);
        let accounts = s::Ledgers::new(&actual);
        let reference_accounts = s::Ledgers::new(&fixed);
        accounts.save(&format!("{prefix}-before-drop"));
        let pending = f::encode(&mut actual, &context, &data::views(&scene, [3, 3])).unwrap();
        // 没有观察者残留；唯一既有命令实际保持七Buffer/原source/geometry/Uniform等Read。
        drop((actual, fixed));
        accounts.held(lod);
        accounts.save(&format!("{prefix}-command-held"));
        f::equal(
            &format!("{prefix}-after-renderer-drop"),
            &pending.submit(&context),
            &final_reference,
        );
        super::super::target_budget::support::wait(context.device());
        accounts.zero();
        reference_accounts.zero();
        accounts.save(&format!("{prefix}-final-zero"));
        reference_accounts.save(&format!("{prefix}-reference-final-zero"));
    }
}

fn no_render(actual: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>, prefix: &str) {
    // 先退役已完成的旧版本；空帧可正常退款，不能把历史fee当作当前owner费用。
    s::settle(actual, context);
    let owners = o::Owners::new(actual);
    let count = owners.read_count(context, &format!("{prefix}-no-render-before"));
    let frame = actual.diagnostics().frame_index;
    let last_rendered_work = actual.diagnostics().work;
    let used = s::producer_budget(actual).used_bytes();
    f::encode(actual, context, &[]).unwrap().submit(context);
    assert_eq!(actual.diagnostics().frame_index, frame);
    // NoRender保留最后实际渲染帧诊断，不能把历史dispatch误判为本空帧执行。
    assert_eq!(actual.diagnostics().work, last_rendered_work);
    assert_eq!(actual.upload_pool.test_last_read_resource_count(), 0);
    assert!(actual.scene.draw_count_active_views.iter().all(|v| !*v));
    owners.same(actual);
    assert_eq!(s::producer_budget(actual).used_bytes(), used);
    assert_eq!(
        owners.read_count(context, &format!("{prefix}-no-render-after")),
        count
    );
    f::json(
        &format!("{prefix}-no-render"),
        serde_json::json!({"actual_diagnostics":actual.diagnostics(),
        "diagnostics_origin":"最后实际渲染帧；NoRender未推进frame_index或刷新work",
        "actual_pure_read_tickets":actual.upload_pool.test_last_read_resource_count(),"actual_owner_fee":used,
        "claim":"同source付费owner保留；零Count编码/Read/活动view；不是把缓存图当执行"}),
    );
}
