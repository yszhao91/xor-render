//! 每个实际Buffer/Texture/BG观察者同步持原allocation凭证，避免早退款。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, scene::visibility::lod::LodFrameBindings,
};
pub(super) type BufferOwner = (wgpu::Buffer, ResourceLease);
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
            let leases = input.storage_leases().unwrap();
            buffers.extend(
                tables
                    .into_iter()
                    .zip(leases)
                    .map(|(buffer, lease)| (buffer.clone(), lease.clone())),
            );
        }
        if let (Some(buffer), Some(lease)) = (input.bounds_buffer(), input.bounds_lease()) {
            buffers.push((buffer.clone(), lease.clone()));
        }
        if let (Some(buffer), Some(lease)) = (input.attribute_buffer(), input.attribute_lease()) {
            buffers.push((buffer.clone(), lease.clone()));
        }
        if let Some(lod) = &scene.lod {
            buffers.extend(lod.test_allocation_owners());
        }
        let materials = scene.materials.as_ref().unwrap();
        Self {
            textures: assets
                .textures
                .iter()
                .map(|asset| materials.test_asset_texture_with_resource(&asset.key))
                .collect(),
            groups: materials.test_bindings_with_resources(),
            sampling: materials.test_sampling_owners(),
            buffers,
            lod_groups: scene.lod.as_ref().and_then(|lod| lod.test_frame_bindings()),
        }
    }
    pub(super) fn assert_geometry_same(
        &self,
        renderer: &WgpuCanvasRenderer,
        assets: &RenderAssetSnapshot,
    ) {
        let current = Self::new(renderer, assets);
        assert_eq!(self.buffers.len(), current.buffers.len());
        for (old, new) in self.buffers.iter().zip(&current.buffers) {
            assert_eq!(
                old.0, new.0,
                "纯纹理质量不重建实际geometry/object/bounds/LOD"
            );
            assert!(old.1.same_allocation(&new.1));
        }
        match (&self.lod_groups, &current.lod_groups) {
            (Some(old), Some(new)) => assert!(old.test_same_groups(new), "14实际LOD输入绑定复用"),
            (None, None) => (),
            _ => panic!("纹理质量不能改变LOD owner存在性"),
        }
    }
    pub(super) fn assert_texture_same(
        &self,
        renderer: &WgpuCanvasRenderer,
        assets: &RenderAssetSnapshot,
    ) {
        let current = Self::new(renderer, assets);
        for (old, new) in self.textures.iter().zip(&current.textures) {
            assert_eq!(old.0, new.0);
            assert!(old.1.same_allocation(&new.1));
        }
    }
    pub(super) fn verify_original_bytes(
        &self,
        context: &Arc<GpuContext>,
        assets: &RenderAssetSnapshot,
    ) {
        for ((texture, _), asset) in self.textures.iter().zip(&assets.textures) {
            for (mip, source) in asset.mips.iter().enumerate() {
                let bytes = super::payload::read_mip(
                    texture,
                    mip as u32,
                    [source.width, source.height],
                    context,
                );
                assert_eq!(
                    bytes.as_slice(),
                    source.rgba8.as_ref(),
                    "旧Full实际bytes不被COW重写"
                );
            }
        }
    }
}
