//! 每个原账本保存真实限额/活费用；末尾旧完整Pending越过renderer销毁后实际绘制。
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
    pub(super) fn held(&self) {
        for (name, b) in &self.0 {
            if [
                "geometry",
                "textures",
                "object_material_sampling",
                "target_uniform_shadow",
            ]
            .contains(name)
            {
                assert!(b.used_bytes() > 0, "真实旧命令保留原{name}费用");
            }
        }
    }
    pub(super) fn zero(&self) {
        for (name, b) in &self.0 {
            assert_eq!(b.used_bytes(), 0, "所有actual owners退出后{name}归零");
        }
    }
}
pub(super) fn texture_only(renderer: &WgpuCanvasRenderer) {
    let d = renderer.diagnostics();
    assert!(!d.scene_mesh_rebuilt && !d.scene_bounds_rebuilt && !d.spatial.tree_rebuilt);
    assert_eq!(
        d.uploaded_vertex_bytes
            + d.uploaded_index_bytes
            + d.uploaded_instance_bytes
            + d.uploaded_bounds_bytes
            + d.uploaded_material_parameter_bytes,
        0,
        "编码/质量独立事务不能上传geometry/object/bounds/Material64"
    );
}
pub(super) fn stable(renderer: &WgpuCanvasRenderer, label: &str) {
    texture_only(renderer);
    let d = renderer.diagnostics();
    assert_eq!(d.texture_residency.uploaded_sampling_uniform_bytes, 0);
    assert_eq!(d.material_bind_groups_created, 0);
    assert_eq!(d.replayed_upload_bytes, 0);
    let base = super::super::super::SCENE_PARAMS_SIZE
        + if renderer.scene.lod_active_views[0] {
            224
        } else {
            0
        };
    // legacy None相机Post仍是同16view实际slab的48B前缀（E50默认行为）。
    assert_eq!(
        d.frame_upload_bytes,
        base + 48,
        "稳定帧只Scene/Post/LOD必要UBO Copy，没有任何新纹理块上传"
    );
    f::json(
        label,
        serde_json::json!({"actual_diagnostics":d,"expected_existing_uniform_copy_bytes":base+48}),
    );
}
