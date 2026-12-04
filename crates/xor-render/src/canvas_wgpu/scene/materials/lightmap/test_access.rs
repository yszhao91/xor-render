//! cfg(test)只读借原缓存与同paid owner，不外曝可变管理器或构造假资源。
impl super::super::MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn test_lightmaps(
        &self,
    ) -> &crate::canvas_wgpu::scene::textures::lightmaps::LightmapCache {
        &self.textures.lightmaps
    }
}
