//! 所有真实句柄观察都持同分配票据；纹理旧BG与目录观察者分开释放。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceLease},
    scene::visibility::lod::LodFrameBindings,
};
type Owner = (wgpu::Buffer, ResourceLease);

pub(super) struct Directories {
    geometry: Vec<Owner>,
    tables: Vec<Owner>,
    bounds: Owner,
    material: Owner,
    lod: [Owner; 11],
    lod_bindings: LodFrameBindings,
    count: Option<([Owner; 7], wgpu::BindGroup)>,
}
impl Directories {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let scene = &renderer.scene;
        let input = &scene.instance_buffers;
        let lod = scene.lod.as_ref().unwrap();
        Self {
            geometry: scene
                .geometry_pages
                .test_pages()
                .into_iter()
                .flatten()
                .collect(),
            tables: input
                .storage_buffers()
                .unwrap()
                .into_iter()
                .zip(input.storage_leases().unwrap())
                .map(|(buffer, lease)| (buffer.clone(), lease.clone()))
                .collect(),
            bounds: (
                input.bounds_buffer().unwrap().clone(),
                input.bounds_lease().unwrap().clone(),
            ),
            material: (
                input.material_buffer().unwrap().clone(),
                input.material_lease().unwrap().clone(),
            ),
            lod: lod.test_allocation_owners(),
            lod_bindings: lod.test_frame_bindings().unwrap(),
            count: lod
                .draw_count()
                .map(|v| (v.test_buffers(), v.test_bindings())),
        }
    }
    pub(super) fn same(&self, renderer: &WgpuCanvasRenderer, tables: bool) {
        let now = Self::new(renderer);
        same_slice(&self.geometry, &now.geometry);
        same(&self.bounds, &now.bounds);
        same_slice(&self.lod, &now.lod);
        match (&self.count, &now.count) {
            (Some((a, bg)), Some((b, next))) => {
                same_slice(a, b);
                assert_eq!(bg, next);
            }
            (None, None) => (),
            _ => panic!("纹理修订不能更改实际Count目录存在性"),
        }
        if tables {
            same_slice(&self.tables, &now.tables);
            same(&self.material, &now.material);
            assert!(self.lod_bindings.test_same_groups(&now.lod_bindings));
        }
    }
}
fn same(a: &Owner, b: &Owner) {
    assert_eq!(a.0, b.0);
    assert!(a.1.same_allocation(&b.1));
}
fn same_slice(a: &[Owner], b: &[Owner]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        same(a, b);
    }
}

pub(super) struct TextureReaders {
    pub(super) texture: (wgpu::Texture, ResourceLease),
    groups: Vec<(wgpu::BindGroup, Vec<ResourceLease>)>,
}
impl TextureReaders {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let cache = renderer.scene.materials.as_ref().unwrap();
        Self {
            texture: cache.test_asset_texture_with_resource("revision-image"),
            groups: cache.test_bindings_with_resources(),
        }
    }
    pub(super) fn different(&self, renderer: &WgpuCanvasRenderer) {
        let now = Self::new(renderer);
        assert_ne!(self.texture.0, now.texture.0);
        assert!(!self.texture.1.same_allocation(&now.texture.1));
        assert!(!self.groups.is_empty() && !now.groups.is_empty());
        assert!(self
            .groups
            .iter()
            .all(|(old, _)| now.groups.iter().all(|(new, _)| old != new)));
    }
    pub(super) fn same(&self, renderer: &WgpuCanvasRenderer) {
        let now = Self::new(renderer);
        assert_eq!(self.texture.0, now.texture.0);
        assert!(self.texture.1.same_allocation(&now.texture.1));
    }
}

pub(super) struct Ledgers(Vec<(&'static str, ResourceBudget)>);
impl Ledgers {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let s = &renderer.scene;
        Self(vec![
            ("geometry", s.geometry_pages.budget().clone()),
            ("textures", s.resident_texture_budget.clone()),
            ("tables", s.instance_buffers.resource_budget().clone()),
            ("visibility", s.visibility_budget.clone()),
            ("lod_count", s.lod_budget.clone()),
            ("targets", s.target_budget.clone()),
            ("local_lights", s.local_lighting.budget.clone()),
            ("m1", s.occlusion.test_budget()),
        ])
    }
    pub(super) fn used(&self) -> Vec<u64> {
        self.0.iter().map(|(_, b)| b.used_bytes()).collect()
    }
    pub(super) fn save(&self, label: &str) {
        fixture::json(
            label,
            serde_json::json!({"actual_ledgers":self.0.iter().map(|(name,b)|
            serde_json::json!({"name":name,"used":b.used_bytes(),"limit":b.limit_bytes()})).collect::<Vec<_>>()}),
        );
    }
    pub(super) fn zero(&self) {
        for (name, budget) in &self.0 {
            assert_eq!(budget.used_bytes(), 0, "最后owner释放后{name}归零");
        }
    }
}
