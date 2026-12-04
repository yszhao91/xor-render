//! 在新pending Texture已构造、pool未commit窗口注入原scope故障，保旧计划可执行。
use super::*;
pub(super) fn run(
    ctx: &Arc<xor_gpu::GpuContext>,
    _project: &f::Project,
    source: &xor_asset::shader_module_asset::CookedShaderModule,
    golden: &Value,
) -> Value {
    let old = &golden["numeric_cases"][0];
    let new = &golden["numeric_cases"][2];
    let mut renderer = f::renderer(ctx, f::config());
    let old_resources = setup::resources(old);
    let programs = setup::prepare(&mut renderer, source, &old_resources);
    let old_reads = setup::reads(old);
    let old_req = setup::request(&old_resources, &old_reads, old);
    let old_plan = renderer
        .plan_fullscreen_sequence(&programs, &old_req)
        .unwrap();
    let old_probe = access::plan(&old_plan);
    let before = f::charges(&renderer);
    let pool_before = access::pool(&renderer);
    let resources = setup::resources(new);
    let reads = setup::reads(new);
    let req = setup::request(&resources, &reads, new);
    let mut witness = None;
    let error = match renderer.test_plan_fullscreen_pending_fault(&programs, &req, &mut witness) {
        Err(e) => e,
        Ok(_) => panic!("已知scope故障必须拒绝"),
    };
    match &error {
        ComputeError::Renderer(CanvasRenderError::ProgramPreparationFailed { stage, .. }) => {
            assert_eq!(*stage, "author Fullscreen resources")
        }
        other => panic!("预期真实资源scope错误，实际{other:?}"),
    }
    let witness = witness.expect("必须真正经过pending窗口");
    assert!(witness.live_at_capture);
    assert_eq!(witness.owners.len(), 2);
    assert!(witness.owners.iter().all(|w| w.strong_count() == 0));
    let pool_after_error = access::pool(&renderer);
    let fees_after_error = f::charges(&renderer);
    assert_eq!(
        pool_after_error, pool_before,
        "失败不能把半成品入池或改commit统计"
    );
    assert_eq!(fees_after_error, before);
    assert!(old_probe.execution.strong_count() > 0);
    assert_eq!(renderer.scene.compute_test_live_programs(), 2);
    let old_weak = old_probe.execution;
    drop((old_probe.targets, old_probe.buffers));
    let mut frame =
        ctx.create_frame_encoder(Some("old Fullscreen survives expected resource failure"));
    let ticket = renderer
        .encode_fullscreen_sequence(&mut frame, old_plan)
        .unwrap();
    let sequence = ctx.submit_frame(frame.finish()).unwrap().sequence();
    let result = f::read(ctx, ticket).unwrap();
    let numerical = setup::verify(&result, old, sequence);
    drop(result);
    assert_eq!(old_weak.strong_count(), 0);
    let record = json!({"expected_error":error.to_string(),"new_pending_owners_observed":witness.owners.len(),"pending_owners_alive_at_capture":witness.live_at_capture,"pending_owners_retired_after_failure":witness.owners.iter().all(|w|w.strong_count()==0),"fees_before":before,"pool_before":pool_before,"pool_after_error":pool_after_error,"fees_after_error":fees_after_error,"old_frame_numerical":numerical,"note":"pool counters are successful commits, not physical API attempt counters"});
    drop(programs);
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    let budget = renderer.scene.capture_resource_budget();
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0);
    record
}
