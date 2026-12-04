//! 新Graphics Owner的取消、跨域和在途COW；复用同Context/Prepared/golden。
use super::{f, setup, *};
use crate::canvas_wgpu::compute::fullscreen::test_access as access;
use crate::canvas_wgpu::{ComputeError, PreparedFullscreenProgram, WgpuCanvasRenderer};
use std::{sync::Arc, time::Duration};
pub(super) fn run(
    ctx: &Arc<xor_gpu::GpuContext>,
    project: &f::Project,
    renderer: &mut WgpuCanvasRenderer,
    programs: Vec<PreparedFullscreenProgram>,
    golden: &Value,
) -> Value {
    let cases = golden["numeric_cases"].as_array().unwrap();
    let c = &cases[0];
    let resources = setup::resources(c);
    let reads = setup::reads(c);
    let req = setup::request(&resources, &reads, c);
    let source = project.cook("wgsl");
    // 第二个Prepared为同Context、另一Renderer的真实PSO；不能只检查首个。
    let mut foreign = f::renderer(ctx, f::config());
    let foreign_base = f::charges(&foreign);
    let foreign_program = foreign
        .prepare_fullscreen_program(
            &source,
            &setup::program_request("fs_transform"),
            &bindings(),
            (&resources).into(),
        )
        .unwrap();
    let mixed = vec![programs[0].clone(), foreign_program];
    let before = f::charges(renderer);
    let foreign_error = match renderer.plan_fullscreen_sequence(&mixed, &req) {
        Err(e) => e,
        Ok(_) => panic!("第二foreign Prepared必须拒绝"),
    };
    assert!(matches!(&foreign_error, ComputeError::Invalid(_)));
    assert_eq!(f::charges(renderer), before);
    let foreign_after_refusal = f::charges(renderer);
    let foreign_live_before_drop = foreign.scene.compute_test_live_programs();
    let own_live_after_refusal = renderer.scene.compute_test_live_programs();
    assert_eq!(foreign_live_before_drop, 1);
    assert_eq!(own_live_after_refusal, 2);
    drop(mixed);
    let foreign_live_after_drop = foreign.scene.compute_test_live_programs();
    assert_eq!(foreign_live_after_drop, 0);
    let foreign_fees_after_drop = f::charges(&foreign);
    assert_eq!(foreign_fees_after_drop, foreign_base);
    let foreign_record = json!({"error":foreign_error.to_string(),"own_charges_before":before,"own_charges_after":foreign_after_refusal,"own_live_programs":own_live_after_refusal,"foreign_live_before_handle_drop":foreign_live_before_drop,"foreign_live_after_handle_drop":foreign_live_after_drop,"foreign_charges_before":foreign_base,"foreign_charges_after":foreign_fees_after_drop});
    drop(foreign);
    drop(source);
    // 真跨Context在claim前拒绝，外来空frame依然能够正常提交。
    let other = f::context();
    let mut wrong = other.create_frame_encoder(Some("expected foreign Fullscreen refusal"));
    let plan = renderer.plan_fullscreen_sequence(&programs, &req).unwrap();
    let refusal_weak = access::plan(&plan).execution;
    let cross_error = match renderer.encode_fullscreen_sequence(&mut wrong, plan) {
        Err(e) => e,
        Ok(_) => panic!("跨Context必须拒绝"),
    };
    assert!(matches!(&cross_error, ComputeError::ContextMismatch));
    let cross_owner_after_refusal = refusal_weak.strong_count();
    assert_eq!(cross_owner_after_refusal, 0);
    let empty_sequence = other.submit_frame(wrong.finish()).unwrap().sequence();
    other
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    let cross_fees_after_refusal = f::charges(renderer);
    assert_eq!(cross_fees_after_refusal, before);
    // A/B相同extent而uniform不同；C改extent。三帧均未submit，busy owner不得重用。
    assert_eq!(cases[0]["extent"], cases[1]["extent"]);
    assert_ne!(cases[0]["extent"], cases[2]["extent"]);
    let (fa, ta, pa) = setup::encode(renderer, ctx, &programs, &cases[0], "Fullscreen old A");
    let (fb, tb, pb) = setup::encode(
        renderer,
        ctx,
        &programs,
        &cases[1],
        "Fullscreen new uniform B",
    );
    let (fc, tc, pc) = setup::encode(
        renderer,
        ctx,
        &programs,
        &cases[2],
        "Fullscreen new extent C",
    );
    let in_flight_charges = f::charges(renderer);
    let in_flight_owners = [
        pa.execution.strong_count(),
        pb.execution.strong_count(),
        pc.execution.strong_count(),
    ];
    assert!(in_flight_owners.iter().all(|n| *n > 0));
    let (target_relations, buffer_relations) = {
        let probes = [&pa, &pb, &pc];
        for (i, a) in probes.iter().enumerate() {
            for b in &probes[..i] {
                assert!(
                    a.targets.iter().all(|id| !b.targets.contains(id)),
                    "busy附件物理身份不能重用"
                );
                assert!(
                    a.buffers.iter().all(|id| !b.buffers.contains(id)),
                    "uniform版本必须独立"
                );
            }
        }
        (
            access::relations(&probes, true),
            access::relations(&probes, false),
        )
    };
    let weak = [
        pa.execution.clone(),
        pb.execution.clone(),
        pc.execution.clone(),
    ];
    // 非拥有真身份只在同live scope比较，日志仅留关系标签。
    drop((pa, pb, pc));
    let sc = ctx.submit_frame(fc.finish()).unwrap().sequence();
    let sb = ctx.submit_frame(fb.finish()).unwrap().sequence();
    let sa = ctx.submit_frame(fa.finish()).unwrap().sequence();
    assert!(sc < sb && sb < sa);
    let rc = f::read(ctx, tc).unwrap();
    let rb = f::read(ctx, tb).unwrap();
    let ra = f::read(ctx, ta).unwrap();
    let numerical = vec![
        setup::verify(&ra, &cases[0], sa),
        setup::verify(&rb, &cases[1], sb),
        setup::verify(&rc, &cases[2], sc),
    ];
    let after_read_owners = weak.iter().map(|w| w.strong_count()).collect::<Vec<_>>();
    assert_eq!(after_read_owners, vec![0; 3]);
    assert_eq!(renderer.scene.compute_test_live_programs(), 2);
    let held = f::charges(renderer);
    assert_eq!(held[0], before[0]);
    assert_eq!(held[2], before[2]);
    let cache = access::pool(renderer);
    assert!(held[1] >= cache[2]);
    drop((ra, rb, rc));
    let after_results = f::charges(renderer);
    assert!(held[1] > after_results[1], "结果只保CPU收费，drop后释放");
    // 编码后取消且丢掉外部Prepared，Ticket仍须保PSO直到NotSubmitted消费。
    let baseline = f::charges(renderer);
    let program_weak = access::programs(&programs);
    let (cancelled, ticket, probe) =
        setup::encode(renderer, ctx, &programs, c, "expected Fullscreen cancel");
    let execution_weak = probe.execution;
    drop((probe.targets, probe.buffers));
    drop(programs);
    let cancel_live_before_frame_drop = renderer.scene.compute_test_live_programs();
    assert_eq!(cancel_live_before_frame_drop, 2);
    drop(cancelled);
    let cancel_programs_held = program_weak
        .iter()
        .map(|w| w.strong_count())
        .collect::<Vec<_>>();
    let cancel_execution_held = execution_weak.strong_count();
    assert!(cancel_programs_held.iter().all(|n| *n > 0));
    assert!(cancel_execution_held > 0);
    let cancel_error = match f::read(ctx, ticket) {
        Err(e) => e,
        Ok(_) => panic!("未提交不能读出有效像素"),
    };
    assert!(matches!(&cancel_error, ComputeError::NotSubmitted));
    let cancel_execution_after_read = execution_weak.strong_count();
    let cancel_programs_after_read = program_weak
        .iter()
        .map(|w| w.strong_count())
        .collect::<Vec<_>>();
    let cancel_live_after_read = renderer.scene.compute_test_live_programs();
    let cancel_fees_after_read = f::charges(renderer);
    let recovery_pending = renderer.upload_pool.scene_recovery_pending();
    assert_eq!(cancel_execution_after_read, 0);
    assert_eq!(cancel_programs_after_read, vec![0; 2]);
    assert_eq!(cancel_live_after_read, 0);
    assert_eq!(cancel_fees_after_read, baseline);
    assert!(!recovery_pending);
    json!({"same_context_foreign_second_prepared":foreign_record,
        "cross_context":{"error":cross_error.to_string(),"execution_weak_after_refusal":cross_owner_after_refusal,"charges_before":before,"charges_after":cross_fees_after_refusal,"foreign_empty_frame_sequence":empty_sequence},
        "in_flight_charges":in_flight_charges,"in_flight_execution_weak":in_flight_owners,
        "target_identity_relations":target_relations,"buffer_identity_relations":buffer_relations,
        "reverse_submit_numerical":numerical,"logical_order":["A","B","C"],"submission_order":["C","B","A"],"execution_weak_after_reads":after_read_owners,
        "cpu_result_held_charges":held,"after_results":after_results,
        "cancel":{"error":cancel_error.to_string(),"charges_before":baseline,"charges_after":cancel_fees_after_read,"live_programs_before_frame_drop":cancel_live_before_frame_drop,"execution_weak_after_frame_drop":cancel_execution_held,"program_weak_after_frame_drop":cancel_programs_held,"execution_weak_after_ticket_read":cancel_execution_after_read,"program_weak_after_ticket_read":cancel_programs_after_read,"live_programs_after_ticket_read":cancel_live_after_read,"recovery_pending":recovery_pending},
        "pool_committed_snapshot":access::pool(renderer),"identity_note":"only scope-local equality labels; no serialized allocation identity"})
}
