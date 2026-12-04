//! 只克隆原账本Atomic owner，不延长任何资源票据寿命；顺序与typed九域一一核。
use crate::{
    canvas_wgpu::{resource_budget::ResourceBudget, WgpuCanvasRenderer},
    production::{RendererResourceSnapshot, ResourceBudgetDomain as D},
};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
pub(super) struct Ledgers {
    pub budgets: [ResourceBudget; 9],
    staging: Arc<AtomicU64>,
}
impl Ledgers {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let s = &renderer.scene;
        Self {
            budgets: [
                s.geometry_pages.budget().clone(),
                s.instance_buffers.resource_budget().clone(),
                s.visibility_budget.clone(),
                s.lod_budget.clone(),
                s.target_budget.clone(),
                s.resident_texture_budget.clone(),
                s.local_lighting.budget.clone(),
                s.occlusion.test_budget(),
                s.environment.test_budget(),
            ],
            staging: renderer.upload_pool.test_reserved_owner(),
        }
    }
    pub(super) fn used(&self) -> [u64; 10] {
        std::array::from_fn(|i| {
            if i == 9 {
                self.staging.load(Ordering::Acquire)
            } else {
                self.budgets[i].used_bytes()
            }
        })
    }
    pub(super) fn check(&self, snapshot: &RendererResourceSnapshot) {
        let domains = [
            D::Geometry,
            D::SceneTables,
            D::Visibility,
            D::MeshLod,
            D::FrameTargets,
            D::MaterialTextures,
            D::LocalLighting,
            D::Occlusion,
            D::Environment,
        ];
        for ((actual, budget), domain) in snapshot.budgets.iter().zip(&self.budgets).zip(domains) {
            assert_eq!(actual.domain, domain);
            assert_eq!(actual.live_charged_bytes, budget.used_bytes());
            assert_eq!(actual.limit_bytes, budget.limit_bytes());
        }
        assert_eq!(
            snapshot.uploads.live_charged_bytes,
            self.staging.load(Ordering::Acquire)
        );
    }
}
pub(super) fn query(
    renderer: &WgpuCanvasRenderer,
    ledgers: &Ledgers,
    context: &xor_gpu::GpuContext,
    label: &str,
) -> RendererResourceSnapshot {
    // 只读比较窗之前先由夹具完成已提交工作；未提交/取消的封套不会因此提交。
    // getter本身没有wait/poll；不能把真实完成回调自然变化误判成查询副作用。
    super::super::target_budget::support::wait(context.device());
    let before = ledgers.used();
    let queue = renderer.upload_pool.resource_snapshot();
    let sequence = renderer.scene.temporal_submitted_sequence();
    let diagnostic = renderer.diagnostics().clone();
    let first = renderer.resource_diagnostics();
    for _ in 0..8 {
        assert_eq!(first, renderer.resource_diagnostics());
    }
    assert_eq!(before, ledgers.used());
    assert_eq!(queue, renderer.upload_pool.resource_snapshot());
    assert_eq!(sequence, renderer.scene.temporal_submitted_sequence());
    assert_eq!(&diagnostic, renderer.diagnostics());
    ledgers.check(&first);
    assert_eq!(
        first.uploads.limit_bytes,
        renderer.upload_pool.test_resource_limit()
    );
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&first).unwrap());
    first
}
