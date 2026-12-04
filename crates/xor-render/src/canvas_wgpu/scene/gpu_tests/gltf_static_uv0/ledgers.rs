//! 六个原账本的只读观察者；不创建新resource lease或镜像费用。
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
                "objects_material_sampling",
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
        serde_json::json!({"name":name,"limit":b.limit_bytes(),"used":b.used_bytes()})).collect::<Vec<_>>()}),
        );
    }
    pub(super) fn zero(&self) {
        for (name, b) in &self.0 {
            assert_eq!(b.used_bytes(), 0, "actual {name}最后owner退款");
        }
    }
}
