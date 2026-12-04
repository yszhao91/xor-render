//! 真实额度拒绝与真实VS/FS链接失败分开，不能让早期预算遮住错误路径。
use super::*;
const BAD: &str = r#"
@vertex fn vs(@builtin(vertex_index) index:u32)->@builtin(position) vec4f {
 let positions=array(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.));return vec4f(positions[index],0.,1.);
}
@fragment fn bad(@location(0) missing:vec3f)->@location(0) vec4f{return vec4f(missing,1.);}
"#;
pub(super) fn run(
    ctx: &Arc<xor_gpu::GpuContext>,
    project: &f::Project,
    source: &xor_asset::shader_module_asset::CookedShaderModule,
    case: &Value,
) -> Value {
    let resources = setup::resources(case);
    let mut cfg = f::config();
    cfg.scene_optional_pipeline_limit = 2;
    let mut renderer = f::renderer(ctx, cfg);
    let programs = setup::prepare(&mut renderer, source, &resources);
    let before = f::charges(&renderer);
    let quota_error = match renderer.prepare_fullscreen_program(
        source,
        &setup::program_request("fs_pattern"),
        &[],
        (&resources).into(),
    ) {
        Err(e) => e,
        Ok(_) => panic!("第三真实PSO不能越过2额度"),
    };
    let quota_values = match &quota_error {
        ComputeError::Renderer(CanvasRenderError::SceneProgramBudgetExceeded {
            prepared_pipelines,
            requested_pipelines,
            max_pipelines,
        }) => {
            let actual = [*prepared_pipelines, *requested_pipelines, *max_pipelines];
            assert_eq!(actual, [2, 1, 2]);
            actual
        }
        other => panic!("真实PSO额度错误域{other:?}"),
    };
    let quota_live_after = renderer.scene.compute_test_live_programs();
    let quota_fees_after = f::charges(&renderer);
    assert_eq!(quota_live_after, 2);
    assert_eq!(quota_fees_after, before);
    let quota_record = json!({"error":quota_error.to_string(),"prepared_requested_max":quota_values,"fees_before":before,"fees_after":quota_fees_after,"live_programs_after":quota_live_after});
    drop(programs);
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    drop(renderer);
    // Module各入口各自合法，缺失interstage location只在真实graphics PSO链接时失败。
    std::fs::write(project.root.join("fullscreen-bad-interface.wgsl"), BAD).unwrap();
    std::fs::write(project.root.join("Assets/Compute/reverse.wgsl"), BAD).unwrap();
    let bad = project.cook("wgsl");
    let mut renderer = f::renderer(ctx, f::config());
    let before = f::charges(&renderer);
    let pool = access::pool(&renderer);
    let error = match renderer.prepare_fullscreen_program(
        &bad,
        &setup::program_request("bad"),
        &[],
        (&ComputeDispatchRequest::default()).into(),
    ) {
        Err(e) => e,
        Ok(_) => panic!("缺失VS输出的FS位置必须链接失败"),
    };
    match &error {
        ComputeError::Renderer(CanvasRenderError::ProgramPreparationFailed { stage, .. }) => {
            // Fullscreen 只适配空顶点布局；真实链接错误归统一 Graphics PSO 创建窗口。
            assert_eq!(*stage, "author graphics program")
        }
        other => panic!("应实际GPU链接拒绝，非parse/额度错误{other:?}"),
    }
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    assert_eq!(f::charges(&renderer), before);
    assert_eq!(access::pool(&renderer), pool);
    // 原author恢复，不改持久示例或后续验收源。
    std::fs::write(
        project.root.join("Assets/Compute/reverse.wgsl"),
        include_str!("../../../fullscreen/fixtures/two_pass.wgsl"),
    )
    .unwrap();
    let restored = project.cook("wgsl");
    assert_eq!(restored.report().digest(), source.report().digest());
    json!({"exact_two_pipeline_quota":quota_record,"charges_before_failure":before,"pool_before_failure":pool,"pool_after_failure":access::pool(&renderer),"real_interface_failure":error.to_string(),"after_failure_programs":renderer.scene.compute_test_live_programs(),"after_failure_charges":f::charges(&renderer),"source_restored":true})
}
