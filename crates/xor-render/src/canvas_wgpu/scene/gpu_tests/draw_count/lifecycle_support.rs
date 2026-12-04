//! 七个既有账本只借权威ledger；观察者不新建第二额度或伪造allocation身份。
use super::{fixture as f, *};
use crate::canvas_wgpu::resource_budget::ResourceBudget;

pub(super) fn producer_budget(renderer: &WgpuCanvasRenderer) -> ResourceBudget {
    if renderer.scene.lod_enabled {
        renderer.scene.lod_budget.clone()
    } else {
        renderer.scene.visibility_budget.clone()
    }
}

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
            ("visibility_caster_count", s.visibility_budget.clone()),
            ("lod_count", s.lod_budget.clone()),
            ("target_uniform_shadow", s.target_budget.clone()),
            ("local_lighting", s.local_lighting.budget.clone()),
        ])
    }
    pub(super) fn save(&self, label: &str) {
        f::json(
            label,
            serde_json::json!({"schema":"XOR_DRAW_COUNT_LEDGER_V1","actual_accounts":self.0.iter()
            .map(|(name,v)|serde_json::json!({"name":name,"limit":v.limit_bytes(),"used":v.used_bytes()})).collect::<Vec<_>>() }),
        );
    }
    pub(super) fn held(&self, lod: bool) {
        let name = if lod {
            "lod_count"
        } else {
            "visibility_caster_count"
        };
        assert!(
            self.0.iter().find(|v| v.0 == name).unwrap().1.used_bytes() > 0,
            "释放renderer后实际原Args/Count读者仍收费"
        );
    }
    pub(super) fn zero(&self) {
        for (name, budget) in &self.0 {
            assert_eq!(
                budget.used_bytes(),
                0,
                "全部资源/命令释放后原{name}账本退款"
            );
        }
    }
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    // 仅退役已真实完成的旧journal；不会插入submit，且必须先于唯一新取消Pending。
    drop(renderer.upload_pool.begin(context.device()).unwrap());
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
}
