//! 新附件/读回同Target账本的cold联合额度，不套用旧Compute常数。
mod fault;
mod pso;
use super::{f, setup, *};
use crate::canvas_wgpu::compute::fullscreen::test_access as access;
use crate::canvas_wgpu::{CanvasRenderError, ComputeError};
use std::sync::Arc;
pub(super) fn run(ctx: &Arc<xor_gpu::GpuContext>, project: &f::Project, golden: &Value) -> Value {
    let source = project.cook("wgsl");
    let case = &golden["numeric_cases"][0];
    let resources = setup::resources(case);
    let reads = setup::reads(case);
    let req = setup::request(&resources, &reads, case);
    let mut probe = f::renderer(ctx, f::config());
    let programs = setup::prepare(&mut probe, &source, &resources);
    let base = f::charges(&probe);
    let ledger = probe.scene.capture_resource_budget();
    let plan = probe.plan_fullscreen_sequence(&programs, &req).unwrap();
    let during = f::charges(&probe);
    let delta: [u64; 3] = std::array::from_fn(|i| during[i] - base[i]);
    let observed = access::pool(&probe);
    assert_eq!(observed[2], 7 * 5 * 8 * 2);
    drop(plan);
    let probe_idle_fees = f::charges(&probe);
    assert_eq!(
        probe_idle_fees,
        [base[0], base[1] + observed[2], base[2]],
        "idle附件缓存继续收费"
    );
    drop(programs);
    drop(probe);
    let probe_refund = ledger.used_bytes();
    assert_eq!(probe_refund, 0);
    let mut cases = Vec::new();
    for short in [true, false] {
        let limit = base[1] + delta[1] - u64::from(short);
        let mut cfg = f::config();
        cfg.target_budget_bytes = limit;
        let mut renderer = f::renderer(ctx, cfg);
        let programs = setup::prepare(&mut renderer, &source, &resources);
        let initial = f::charges(&renderer);
        assert_eq!(initial, base);
        let pool_before = access::pool(&renderer);
        let mut witness = None;
        if short {
            // 若费用门错误地进入实际factory，钩子会记录并触发预期scope fault，不能混作正确预算拒绝。
            let error =
                match renderer.test_plan_fullscreen_pending_fault(&programs, &req, &mut witness) {
                    Err(e) => e,
                    Ok(_) => panic!("联合Target少1必须拒绝"),
                };
            let budget_values = match &error {
                ComputeError::Renderer(CanvasRenderError::GpuResourceBudgetExceeded {
                    requested_bytes,
                    reserved_bytes,
                    max_bytes,
                    ..
                }) => {
                    assert_eq!(*max_bytes, limit);
                    assert_eq!(reserved_bytes + requested_bytes, limit + 1);
                    [*reserved_bytes, *requested_bytes, *max_bytes]
                }
                other => panic!("应在附件联合准入拒绝，实际{other:?}"),
            };
            assert!(
                witness.is_none(),
                "费用失败不能先创建pending Texture/执行Buffer"
            );
            assert_eq!(f::charges(&renderer), initial);
            assert_eq!(access::pool(&renderer), pool_before);
            cases.push(json!({"short_by_one":true,"limit":limit,"error":error.to_string(),"factory_entered":witness.is_some(),"budget_values_reserved_requested_max":budget_values,"initial_charges":initial,"final_charges":f::charges(&renderer),"pool_before":pool_before,"pool_after":access::pool(&renderer)}));
        } else {
            let plan = renderer.plan_fullscreen_sequence(&programs, &req).unwrap();
            assert_eq!(f::charges(&renderer)[1], limit);
            let mut frame = ctx.create_frame_encoder(Some("Fullscreen exact Target budget"));
            let ticket = renderer
                .encode_fullscreen_sequence(&mut frame, plan)
                .unwrap();
            let sequence = ctx.submit_frame(frame.finish()).unwrap().sequence();
            let result = f::read(ctx, ticket).unwrap();
            let numerical = setup::verify(&result, case, sequence);
            drop(result);
            let pool = access::pool(&renderer);
            assert_eq!(f::charges(&renderer), [base[0], base[1] + pool[2], base[2]]);
            cases.push(json!({"short_by_one":false,"limit":limit,"numerical":numerical,"initial_charges":initial,"idle_cache_bytes":pool[2],"final_charges":f::charges(&renderer),"pool_after":pool}));
        }
        drop(programs);
        let live_after_drop = renderer.scene.compute_test_live_programs();
        assert_eq!(live_after_drop, 0);
        let target = renderer.scene.capture_resource_budget();
        drop(renderer);
        let refund = target.used_bytes();
        assert_eq!(refund, 0);
        let record = cases.last_mut().unwrap();
        record["live_programs_after_handle_drop"] = json!(live_after_drop);
        record["target_after_renderer_drop"] = json!(refund);
    }
    let fault = fault::run(ctx, project, &source, golden);
    let pso = pso::run(ctx, project, &source, case);
    json!({"probe_base_charges":base,"probe_during_plan_charges":during,"probe_idle_charges":probe_idle_fees,"probe_target_after_renderer_drop":probe_refund,"cold_joint_delta":delta,"target_cases":cases,"pending_fault":fault,"pso":pso,"shared_buffer_upload_gates":"same-version Node3 old Compute GPU gates already passed; new branch targets joint ledger"})
}
