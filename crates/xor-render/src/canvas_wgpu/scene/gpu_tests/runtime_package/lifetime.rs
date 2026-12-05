//! 真实句柄观察配原lease；稳定零资产Copy和取消后同ledger最终归零。
use super::{fixture as f, *};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceLease},
    scene::visibility::lod::LodFrameBindings,
};
type BufferOwner = (wgpu::Buffer, ResourceLease);
pub(super) struct Owners {
    pages: Vec<[BufferOwner; 2]>,
    textures: Vec<(wgpu::Texture, ResourceLease)>,
    sampling: Vec<BufferOwner>,
    lod: Option<[BufferOwner; 11]>,
    bindings: Option<LodFrameBindings>,
}
impl Owners {
    pub(super) fn new(renderer: &WgpuCanvasRenderer, assets: &RenderAssetSnapshot) -> Self {
        let scene = &renderer.scene;
        let cache = scene.materials.as_ref().unwrap();
        Self {
            pages: scene.geometry_pages.test_pages(),
            textures: assets
                .textures
                .iter()
                .map(|asset| cache.test_asset_texture_with_resource(&asset.key))
                .collect(),
            sampling: cache.test_sampling_owners(),
            lod: scene.lod.as_ref().map(|lod| lod.test_allocation_owners()),
            bindings: scene.lod.as_ref().and_then(|lod| lod.test_frame_bindings()),
        }
    }
    pub(super) fn assert_same(&self, renderer: &WgpuCanvasRenderer, assets: &RenderAssetSnapshot) {
        let current = Self::new(renderer, assets);
        assert_eq!(self.pages.len(), current.pages.len());
        for (a, b) in self
            .pages
            .iter()
            .flatten()
            .zip(current.pages.iter().flatten())
        {
            same(a, b);
        }
        for (a, b) in self.textures.iter().zip(&current.textures) {
            assert_eq!(a.0, b.0);
            assert!(a.1.same_allocation(&b.1));
        }
        assert_eq!(self.sampling.len(), current.sampling.len());
        for (a, b) in self.sampling.iter().zip(&current.sampling) {
            same(a, b);
        }
        match (&self.lod, &current.lod) {
            (Some(a), Some(b)) => {
                for (a, b) in a.iter().zip(b) {
                    same(a, b);
                }
            }
            (None, None) => (),
            _ => panic!("稳定帧不得换LOD存在性"),
        }
        match (&self.bindings, &current.bindings) {
            (Some(a), Some(b)) => assert!(a.test_same_groups(b), "14实际LOD绑定稳定复用"),
            (None, None) => (),
            _ => panic!("稳定帧不得换LOD缓存"),
        }
    }
    /// 唯一Delta Copy全取消后的权威恢复，实际可变目录/尾重新创建；不是CPU标记。
    pub(super) fn assert_rebuilt(
        &self,
        renderer: &WgpuCanvasRenderer,
        assets: &RenderAssetSnapshot,
    ) {
        let current = Self::new(renderer, assets);
        for (a, b) in self
            .pages
            .iter()
            .flatten()
            .zip(current.pages.iter().flatten())
        {
            assert_ne!(a.0, b.0);
            assert!(!a.1.same_allocation(&b.1));
        }
        for (a, b) in self.textures.iter().zip(&current.textures) {
            assert_ne!(a.0, b.0);
            assert!(!a.1.same_allocation(&b.1));
        }
        let (Some(old), Some(new)) = (&self.lod, &current.lod) else {
            panic!("Storage取消合同必须保留actual LOD")
        };
        for (a, b) in old.iter().zip(new) {
            assert_ne!(a.0, b.0);
            assert!(!a.1.same_allocation(&b.1));
        }
    }
}
fn same(a: &BufferOwner, b: &BufferOwner) {
    assert_eq!(a.0, b.0);
    assert!(a.1.same_allocation(&b.1));
}

pub(super) fn stable(renderer: &WgpuCanvasRenderer, label: &str) {
    let d = renderer.diagnostics();
    assert!(!renderer.assets_dirty && !renderer.scene_dirty);
    assert_eq!(
        d.uploaded_vertex_bytes
            + d.uploaded_index_bytes
            + d.uploaded_instance_bytes
            + d.uploaded_bounds_bytes
            + d.uploaded_material_parameter_bytes
            + d.texture_residency.uploaded_sampling_uniform_bytes,
        0
    );
    assert_eq!(d.material_bind_groups_created, 0);
    assert_eq!(
        d.environment.source_uploaded_bytes
            + d.environment.params_uploaded_bytes
            + d.local_lighting.uploaded_light_bytes,
        0
    );
    assert_eq!(d.replayed_upload_bytes, 0);
    // 显式单view只有Scene640/Post64和Storage LOD224三次本来必要Copy；纹理padding不混成0。
    let expected = super::super::super::SCENE_PARAMS_SIZE
        + 64
        + if renderer.scene.lod_active_views[0] {
            224
        } else {
            0
        };
    assert_eq!(
        d.frame_upload_bytes, expected,
        "稳定帧全部实际Copy仅相机/Post/LOD参数，没有新资产上传"
    );
    assert_eq!(
        d.frame_upload_copy_commands,
        if renderer.scene.lod_active_views[0] {
            3
        } else {
            2
        }
    );
    f::json(
        label,
        serde_json::json!({"actual_diagnostics":d,"actual_asset_dirty":renderer.assets_dirty,"actual_scene_dirty":renderer.scene_dirty,
        "expected_existing_uniform_copy_bytes":expected,"actual_copy_bytes":d.frame_upload_bytes,"new_asset_copy_bytes":d.frame_upload_bytes-expected}),
    );
}

pub(super) struct Ledgers(Vec<(&'static str, ResourceBudget)>);
impl Ledgers {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let scene = &renderer.scene;
        Self(vec![
            ("geometry", scene.geometry_pages.budget().clone()),
            ("textures", scene.resident_texture_budget.clone()),
            (
                "object_material_sampling",
                scene.instance_buffers.resource_budget().clone(),
            ),
            ("lod", scene.lod_budget.clone()),
            ("target_uniform_shadow", scene.target_budget.clone()),
            ("local_lighting", scene.local_lighting.budget.clone()),
        ])
    }
    pub(super) fn save(&self, label: &str) {
        f::json(
            label,
            serde_json::json!({"actual_accounts":self.0.iter().map(|(name,budget)|serde_json::json!({"name":name,"limit":budget.limit_bytes(),"used":budget.used_bytes()})).collect::<Vec<_>>() }),
        );
    }
    pub(super) fn held(&self) {
        for (name, budget) in &self.0 {
            if [
                "geometry",
                "textures",
                "object_material_sampling",
                "target_uniform_shadow",
            ]
            .contains(name)
            {
                assert!(
                    budget.used_bytes() > 0,
                    "old actual command仍持原{name}账本"
                );
            }
        }
    }
    pub(super) fn zero(&self) {
        for (name, budget) in &self.0 {
            assert_eq!(
                budget.used_bytes(),
                0,
                "所有actual owners/commands释放后{name}原ledger退款"
            );
        }
    }
}
