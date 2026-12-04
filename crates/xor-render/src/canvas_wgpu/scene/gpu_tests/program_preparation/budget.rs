//! 真实GPU预算先拒绝再冷准入；原程序/资源/图像不以CPU计数模拟证明。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::canvas_wgpu::scene::environment::EnvironmentPipelineFlavor;
use crate::canvas_wgpu::scene::instance_binding::SceneBindGroup;
use crate::canvas_wgpu::CanvasRenderError;

struct Frozen {
    cpu: super::super::asset_admission::Snapshot,
    geometry: Vec<(wgpu::Buffer, ResourceLease)>,
    group: SceneBindGroup,
    diagnostics: crate::production::ProductionFrameDiagnostics,
    graph: crate::production::CompiledProductionGraph,
    dirty: (bool, bool, bool),
    pending: usize,
    programs: programs::Programs,
}

impl Frozen {
    fn new(renderer: &WgpuCanvasRenderer) -> Self {
        Self {
            cpu: super::super::asset_admission::snapshot(renderer),
            geometry: owners::geometry(renderer),
            group: renderer.scene.uniform_bind_group.clone(),
            diagnostics: renderer.diagnostics().clone(),
            graph: renderer.scene.graph.clone(),
            dirty: (
                renderer.scene_dirty,
                renderer.assets_dirty,
                renderer.lighting_dirty,
            ),
            pending: renderer.upload_pool.test_pending_transfer_count(),
            programs: programs::Programs::capture(renderer),
        }
    }

    fn unchanged(&self, renderer: &WgpuCanvasRenderer) {
        assert_eq!(self.cpu, super::super::asset_admission::snapshot(renderer));
        let current = owners::geometry(renderer);
        assert_eq!(self.geometry.len(), current.len());
        for ((buffer, lease), (now, ticket)) in self.geometry.iter().zip(current) {
            assert_eq!(buffer, &now);
            assert!(lease.same_allocation(&ticket));
        }
        assert_eq!(self.group, renderer.scene.uniform_bind_group);
        assert_eq!(&self.diagnostics, renderer.diagnostics());
        assert_eq!(self.graph, renderer.scene.graph);
        assert_eq!(
            self.dirty,
            (
                renderer.scene_dirty,
                renderer.assets_dirty,
                renderer.lighting_dirty,
            )
        );
        assert_eq!(
            self.pending,
            renderer.upload_pool.test_pending_transfer_count()
        );
        self.programs.same(renderer);
        self.programs.empty();
    }
}

/// Full与Legacy透明变体的实际句柄去重；同设备内比较，不拿CPU族数当PSO。
fn transparent_pipelines(renderer: &WgpuCanvasRenderer) -> usize {
    let owner = renderer.scene.pipelines.transparent.as_ref().unwrap();
    let mut actual = Vec::new();
    for mode in [
        crate::canvas_scene::EnvironmentMode::Preview,
        crate::canvas_scene::EnvironmentMode::Disabled,
    ] {
        for index in 0..4 {
            let pipeline = owner.get(index / 2 == 1, index % 2 == 1, mode);
            if !actual.contains(pipeline) {
                actual.push(pipeline.clone());
            }
        }
    }
    actual.len()
}

#[test]
#[ignore = "真实GPU：惰性程序预算早拒绝、准确边界冷准入、真实程序稳定复用与原账本退款"]
fn gpu_optional_program_budget_preserves_old_owners_and_admits_exact_bound() {
    let ctx = super::super::draw_count::fixture::context();
    let (source, assets) = fixture::input();
    let empty = fixture::opaque(&source);
    let mut config = fixture::config(DirectionalShadowMode::Cascades2);
    config.scene_optional_pipeline_limit = 0;
    let mut renderer = fixture::renderer(&ctx, &empty, &assets, config, false);
    let legacy =
        renderer.scene.pipelines.environment_flavor == EnvironmentPipelineFlavor::LegacyModes;
    let transparent = if legacy { 8 } else { 4 };
    // 此既有LOD夹具有兼容多命令chunk；DX12的固定MDI不能伪称Count执行。
    let count = ctx.indexed_indirect_count_support().max_count().is_some();
    let exact = transparent + 5 + 10 + if count { 3 } else { 0 };
    let family_mask = 1 | 2 | 8 | if count { 16 } else { 0 };
    renderer.scene.config.scene_optional_pipeline_limit = exact - 1;
    programs::Programs::capture(&renderer).empty();

    let baseline = f::draw(&mut renderer, &ctx, &f::requests(&empty));
    f::save("e63-program-budget-baseline", &renderer, &baseline);
    assert_eq!(renderer.diagnostics().scene_programs.prepared_pipelines, 0);
    fixture::settle(&mut renderer, &ctx);
    // A先编码，未来拒绝不产生B；A仍按原同队列编码顺序真实提交。
    let old_pending = f::encode(&mut renderer, &ctx, &f::requests(&empty)).unwrap();
    renderer.set_scene(&source);
    let frozen = Frozen::new(&renderer);
    let accounts = owners::Ledgers::new(&renderer);
    let before = accounts.used();
    // 该一次故障位仅在真实编译Scope入口消费；预算拒绝必须保留它。
    renderer.scene.test_fail_program_preparation = true;
    let error = f::encode(&mut renderer, &ctx, &f::requests(&source))
        .err()
        .expect("少一条实际PSO额度必须在创建前拒绝");
    f::json(
        "e63-program-budget-rejected",
        serde_json::json!({"error":error.to_string(),"ledger_before":before,
        "ledger_after":accounts.used(),"diagnostics":renderer.diagnostics(),
        "actual_count_authorized":count,"legacy_environment":legacy,
        "compile_fault_unconsumed":renderer.scene.test_fail_program_preparation,
        "boundary":"五个固定惰性程序族；基础Scene/Post/环境卷积不在该费用中"}),
    );
    assert!(matches!(
        error,
        CanvasRenderError::SceneProgramBudgetExceeded {
            prepared_pipelines: 0,
            requested_pipelines,
            max_pipelines,
        } if requested_pipelines == exact && max_pipelines == exact - 1
    ));
    frozen.unchanged(&renderer);
    assert_eq!(accounts.used(), before, "拒绝后纯计划票据完整退款");
    assert!(renderer.scene.test_fail_program_preparation);
    renderer.scene.test_fail_program_preparation = false;
    f::equal(
        "e63-program-budget-old-pending",
        &old_pending.submit(&ctx),
        &baseline,
    );
    drop(frozen);

    // 仅测试私有配置抬到准确边界；产品没有运行中重新设置该额度的API。
    renderer.scene.config.scene_optional_pipeline_limit = exact;
    let cold = f::draw(&mut renderer, &ctx, &f::requests(&source));
    f::save("e63-program-budget-cold", &renderer, &cold);
    let actual = programs::Programs::actual(&renderer, &ctx);
    actual.save("e63-program-budget-real-programs");
    assert_eq!(
        transparent_pipelines(&renderer),
        usize::try_from(transparent).unwrap()
    );
    let seven = owners::Casters::new(&renderer);
    let cold_programs = renderer.diagnostics().scene_programs;
    assert!(cold_programs.recorded);
    assert_eq!(cold_programs.prepared_pipelines, exact);
    assert_eq!(cold_programs.frame_created_pipelines, exact);
    assert_eq!(cold_programs.prepared_family_mask, family_mask);
    assert_eq!(cold_programs.pipeline_limit, exact);
    assert_eq!(cold_programs.creation_attempts, 1);
    assert_eq!(cold_programs.budget_rejections, 1);
    assert_eq!(cold_programs.compilation_failures, 0);
    fixture::settle(&mut renderer, &ctx);

    let warm = f::draw(&mut renderer, &ctx, &f::requests(&source));
    f::equal("e63-program-budget-warm", &warm, &cold);
    actual.same(&renderer);
    seven.same(&renderer);
    let warm_programs = renderer.diagnostics().scene_programs;
    assert_eq!(warm_programs.prepared_pipelines, exact);
    assert_eq!(warm_programs.prepared_family_mask, family_mask);
    assert_eq!(warm_programs.frame_created_pipelines, 0);
    assert_eq!(warm_programs.frame_preparation_cpu_ns, 0);
    assert_eq!(
        warm_programs.creation_attempts,
        cold_programs.creation_attempts
    );
    assert_eq!(
        warm_programs.total_preparation_cpu_ns,
        cold_programs.total_preparation_cpu_ns
    );
    assert_eq!(warm_programs.budget_rejections, 1);
    assert_eq!(warm_programs.compilation_failures, 0);
    f::json(
        "e63-program-budget-cold-warm-facts",
        serde_json::json!({"cold":cold_programs,"warm":warm_programs,
        "actual_transparent_pipelines":transparent_pipelines(&renderer),
        "caster_seven_bytes":seven.bytes(),"actual_ledgers":accounts.used(),
        "proof":"真实PSO句柄/owner同版、RGBA与HDR严格相等；不是FPS或驱动全局编译计数"}),
    );
    drop((actual, seven));
    fixture::settle(&mut renderer, &ctx);
    drop(renderer);
    accounts.save("e63-program-budget-final-ledgers");
    accounts.zero();
}
