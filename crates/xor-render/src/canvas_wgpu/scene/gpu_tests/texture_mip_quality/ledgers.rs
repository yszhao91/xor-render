//! 原六账本观察者不创建资源票据；全部真实renderer释放后最终费用必须零。
use super::{fixture as f, *};
use crate::canvas_wgpu::resource_budget::ResourceBudget;
pub(super) struct Ledgers(Vec<(&'static str, ResourceBudget)>);
impl Ledgers {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let s = &renderer.scene;
        Self(vec![
            ("geometry", s.geometry_pages.budget().clone()),
            ("textures", s.resident_texture_budget.clone()),
            (
                "object_material_sampling",
                s.instance_buffers.resource_budget().clone(),
            ),
            ("lod", s.lod_budget.clone()),
            ("target_uniform_shadow", s.target_budget.clone()),
            ("local_lighting", s.local_lighting.budget.clone()),
        ])
    }
    pub(super) fn save(&self, label: &str) {
        f::json(
            label,
            serde_json::json!({"actual_accounts":self.0.iter().map(|(name,b)|
            serde_json::json!({"name":name,"limit":b.limit_bytes(),"used":b.used_bytes()})).collect::<Vec<_>>() }),
        );
    }
    pub(super) fn zero(&self) {
        for (name, b) in &self.0 {
            assert_eq!(b.used_bytes(), 0, "最后actual owner释放后{name}归零");
        }
    }
    pub(super) fn used(&self) -> Vec<u64> {
        self.0
            .iter()
            .map(|(_, budget)| budget.used_bytes())
            .collect()
    }
}
