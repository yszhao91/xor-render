//! 观察真实owner而不创建第二份目录；仅GPU合同持有原Arc验证精确退款。
use super::*;
impl crate::canvas_wgpu::scene::SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn test_hlod_owner(
        &self,
        lod: bool,
    ) -> Option<Arc<HlodCatalogOwner>> {
        if lod {
            self.hlod.lod.clone()
        } else {
            self.hlod.flat.clone()
        }
    }
}
impl HlodCatalogOwner {
    pub(in crate::canvas_wgpu::scene) fn test_source_bytes(&self) -> u64 {
        self.source.bytes()
    }
    pub(in crate::canvas_wgpu::scene) fn test_host_bytes(&self) -> u64 {
        self.host_bytes_for_test()
    }
}
