//! 真实无效WGSL必须在Scope/Scene提交之前拒绝；不能用CPU模拟错误代替Device验证。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::canvas_wgpu::{scene::instance_binding::SceneBindGroup, CanvasRenderError};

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
                renderer.lighting_dirty
            )
        );
        assert_eq!(
            self.pending,
            renderer.upload_pool.test_pending_transfer_count()
        );
        self.programs.same(renderer);
    }
}

pub(super) fn failed_future(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    future: &CanvasSceneSnapshot,
    baseline: &f::Capture,
    label: &str,
) {
    fixture::settle(renderer, ctx);
    let old_pending = f::encode(renderer, ctx, &f::requests(&fixture::opaque(future))).unwrap();
    renderer.set_scene(future);
    let frozen = Frozen::new(renderer);
    let accounts = owners::Ledgers::new(renderer);
    let before = accounts.used();
    renderer.scene.test_fail_program_preparation = true;
    let error = f::encode(renderer, ctx, &f::requests(future))
        .err()
        .expect("实际Device无效WGSL不得发布候选");
    f::json(
        label,
        serde_json::json!({"error":error.to_string(),"ledger_before":before,"ledger_after":accounts.used(),
        "diagnostics":renderer.diagnostics(),"pending_transfers":renderer.upload_pool.test_pending_transfer_count(),
        "injection":"cfg(test)内置无效WGSL；不是公开用户Shader API"}),
    );
    assert!(matches!(
        error,
        CanvasRenderError::ProgramPreparationFailed { .. }
    ));
    frozen.unchanged(renderer);
    assert_eq!(
        accounts.used(),
        before,
        "所有纯计划票据与候选错误退出后退款"
    );
    assert!(
        !renderer.scene.test_fail_program_preparation,
        "注入由实际staging一次消费"
    );
    f::equal(
        &format!("{label}-old-image"),
        &old_pending.submit(ctx),
        baseline,
    );
}

pub(super) fn zero_budget(
    ctx: &Arc<GpuContext>,
    future: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mut config: ProductionRendererConfig,
    label: &str,
) {
    // 零额度只用于合法M1分支，不能误把LOD/M1配置拒绝当预算事实。
    config.gpu_mesh_lod = false;
    config.gpu_occlusion_producer = true;
    config.occlusion_producer_budget_bytes = 0;
    let mut renderer = fixture::renderer(ctx, future, assets, config, false);
    let accounts = owners::Ledgers::new(&renderer);
    let before = accounts.used();
    let frozen = Frozen::new(&renderer);
    let error = f::encode(&mut renderer, ctx, &f::requests(future))
        .err()
        .expect("真实M1资源零额度须纯计划早拒绝");
    f::json(
        label,
        serde_json::json!({"error":error.to_string(),"ledger_before":before,"ledger_after":accounts.used(),
        "m1_limit":0,"program_fact":"所有late缓存仍空；固定构造PSO已合法存在，不混称零PSO"}),
    );
    assert!(matches!(
        error,
        CanvasRenderError::GpuResourceBudgetExceeded { max_bytes: 0, .. }
    ));
    frozen.unchanged(&renderer);
    programs::Programs::capture(&renderer).empty();
    assert_eq!(accounts.used(), before);
    drop((frozen, renderer));
    accounts.zero();
}
