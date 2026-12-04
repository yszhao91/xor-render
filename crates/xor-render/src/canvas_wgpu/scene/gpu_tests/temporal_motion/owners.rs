//! 实际历史/BG配对票据与九个原费用观察；Atomic句柄不延长任何GPU分配寿命。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget, scene::temporal::TemporalBindingsSnapshot,
};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) struct Ledgers {
    budgets: Vec<(&'static str, ResourceBudget)>,
    staging: Arc<AtomicU64>,
}
impl Ledgers {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let scene = &renderer.scene;
        Self {
            budgets: vec![
                ("geometry", scene.geometry_pages.budget().clone()),
                ("textures", scene.resident_texture_budget.clone()),
                (
                    "objects_material_temporal",
                    scene.instance_buffers.resource_budget().clone(),
                ),
                ("visibility_caster_count", scene.visibility_budget.clone()),
                ("lod_count", scene.lod_budget.clone()),
                ("target_uniform_temporal", scene.target_budget.clone()),
                ("local_lighting", scene.local_lighting.budget.clone()),
                ("m1", scene.occlusion.test_budget()),
            ],
            staging: renderer.upload_pool.test_reserved_owner(),
        }
    }
    pub(super) fn used(&self) -> Vec<u64> {
        self.budgets
            .iter()
            .map(|(_, budget)| budget.used_bytes())
            .collect()
    }
    pub(super) fn save(&self, label: &str) {
        json(
            label,
            serde_json::json!({"actual_budgets":self.budgets.iter().map(|(name,b)|
            serde_json::json!({"name":name,"used":b.used_bytes(),"limit":b.limit_bytes()})).collect::<Vec<_>>(),
            "original_upload_pool_reserved":self.staging.load(Ordering::Acquire)}),
        );
    }
    pub(super) fn held(&self) {
        assert!(self.budgets[2].1.used_bytes() > 0);
        assert!(self.budgets[5].1.used_bytes() > 0);
        assert!(self.staging.load(Ordering::Acquire) > 0);
    }
    pub(super) fn zero(&self) {
        for (name, budget) in &self.budgets {
            assert_eq!(
                budget.used_bytes(),
                0,
                "最后owner/命令退出原{name}费用未退款"
            );
        }
        assert_eq!(
            self.staging.load(Ordering::Acquire),
            0,
            "原deferred/上传账本未退款"
        );
    }
}
pub(super) fn inputs(renderer: &WgpuCanvasRenderer) -> TemporalBindingsSnapshot {
    let inputs = renderer.scene.surface_outputs.test_motion_inputs().unwrap();
    assert_eq!(
        inputs.source_count() as usize,
        renderer.scene.mesh.instances.len()
    );
    assert_eq!(
        inputs.previous_input().size(),
        u64::from(inputs.source_count().max(1)) * 144
    );
    assert_eq!(
        inputs.view_uniform().size(),
        16 * u64::from(inputs.view_offset(1))
    );
    inputs
}
pub(super) fn different(a: &TemporalBindingsSnapshot, b: &TemporalBindingsSnapshot) {
    assert_ne!(
        a.previous_input(),
        b.previous_input(),
        "私有previous输入不可被下一encode重写"
    );
    assert_ne!(
        a.view_uniform(),
        b.view_uniform(),
        "每个旧命令的view Uniform必须独立"
    );
}
