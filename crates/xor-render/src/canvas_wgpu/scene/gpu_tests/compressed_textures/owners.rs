//! 冷观察实际句柄和原lease；质量/编码变动不得重建对象、bounds、LOD或几何。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, scene::visibility::lod::LodFrameBindings,
};
type BufferOwner = (wgpu::Buffer, ResourceLease);
pub(super) struct Owners {
    pub(super) textures: Vec<(wgpu::Texture, ResourceLease)>,
    pub(super) groups: Vec<(wgpu::BindGroup, Vec<ResourceLease>)>,
    pub(super) sampling: Vec<BufferOwner>,
    buffers: Vec<BufferOwner>,
    lod_groups: Option<LodFrameBindings>,
}
impl Owners {
    pub(super) fn new(renderer: &WgpuCanvasRenderer, assets: &RenderAssetSnapshot) -> Self {
        let scene = &renderer.scene;
        let input = &scene.instance_buffers;
        let mut buffers = scene
            .geometry_pages
            .test_pages()
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        if let Some(tables) = input.storage_buffers() {
            buffers.extend(
                tables
                    .into_iter()
                    .zip(input.storage_leases().unwrap())
                    .map(|(b, l)| (b.clone(), l.clone())),
            );
        }
        for (buffer, lease) in [
            (input.bounds_buffer(), input.bounds_lease()),
            (input.material_buffer(), input.material_lease()),
        ] {
            if let (Some(buffer), Some(lease)) = (buffer, lease) {
                buffers.push((buffer.clone(), lease.clone()));
            }
        }
        if let Some(lod) = &scene.lod {
            buffers.extend(lod.test_allocation_owners());
        }
        let cache = scene.materials.as_ref().unwrap();
        Self {
            textures: assets
                .textures
                .iter()
                .map(|a| cache.test_asset_texture_with_resource(&a.key))
                .collect(),
            groups: cache.test_bindings_with_resources(),
            sampling: cache.test_sampling_owners(),
            buffers,
            lod_groups: scene.lod.as_ref().and_then(|l| l.test_frame_bindings()),
        }
    }
    pub(super) fn geometry_same(
        &self,
        renderer: &WgpuCanvasRenderer,
        assets: &RenderAssetSnapshot,
    ) {
        let current = Self::new(renderer, assets);
        assert_eq!(self.buffers.len(), current.buffers.len());
        for (a, b) in self.buffers.iter().zip(&current.buffers) {
            assert_eq!(a.0, b.0);
            assert!(a.1.same_allocation(&b.1));
        }
        let (Some(old), Some(new)) = (&self.lod_groups, &current.lod_groups) else {
            panic!("合同必须真实LOD");
        };
        assert!(old.test_same_groups(new), "14实际LOD BG必须稳定复用");
        // 仅改变编码时采样域稳定。改变尾链首层时，288 B 中的来源信息必须换版。
        assert_eq!(self.sampling.len(), 1);
        assert_eq!(current.sampling.len(), 1);
        let same_mips = self
            .textures
            .iter()
            .zip(&current.textures)
            .all(|(a, b)| a.0.mip_level_count() == b.0.mip_level_count());
        for (a, b) in self.sampling.iter().zip(&current.sampling) {
            assert_eq!(a.0 == b.0, same_mips);
            assert_eq!(a.1.same_allocation(&b.1), same_mips);
        }
    }
    pub(super) fn textures_same(
        &self,
        renderer: &WgpuCanvasRenderer,
        assets: &RenderAssetSnapshot,
    ) {
        let current = Self::new(renderer, assets);
        assert_eq!(self.textures.len(), current.textures.len());
        for (a, b) in self.textures.iter().zip(&current.textures) {
            assert_eq!(a.0, b.0);
            assert!(a.1.same_allocation(&b.1));
        }
    }
    pub(super) fn textures_changed(
        &self,
        renderer: &WgpuCanvasRenderer,
        assets: &RenderAssetSnapshot,
    ) {
        let current = Self::new(renderer, assets);
        for (a, b) in self.textures.iter().zip(&current.textures) {
            assert_ne!(a.0, b.0);
            assert!(!a.1.same_allocation(&b.1));
        }
    }
    pub(super) fn rebuilt(&self, renderer: &WgpuCanvasRenderer, assets: &RenderAssetSnapshot) {
        let current = Self::new(renderer, assets);
        assert_eq!(self.buffers.len(), current.buffers.len());
        for (a, b) in self.buffers.iter().zip(&current.buffers) {
            assert_ne!(a.0, b.0);
            assert!(!a.1.same_allocation(&b.1));
        }
        self.textures_changed(renderer, assets);
    }
}
