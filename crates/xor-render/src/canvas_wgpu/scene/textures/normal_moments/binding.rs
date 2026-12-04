//! 同次配对返回实际View/票据/flags；未使用统计模式绝不创建替代纹理。
use super::owner::{MomentCache, MomentPair};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::textures::TextureCache};
pub(in crate::canvas_wgpu::scene) struct MomentBinding<'a> {
    pub views: [&'a wgpu::TextureView; 2],
    pub leases: [&'a ResourceLease; 2],
    pub flags: u32,
}
impl MomentCache {
    fn pair(&self, key: Option<&str>) -> Option<&MomentPair> {
        self.enabled.then(|| {
            key.and_then(|key| self.pairs.get(key))
                .or(self.bank.as_ref())
                .expect("统计新模式必须已准入16B bank")
        })
    }
}
impl TextureCache {
    pub(in crate::canvas_wgpu::scene) fn normal_statistics_binding(
        &self,
        key: Option<&str>,
    ) -> Option<MomentBinding<'_>> {
        self.normal_moments.pair(key).map(|pair| MomentBinding {
            views: pair.planes.each_ref().map(|p| &p.view),
            leases: pair.planes.each_ref().map(|p| &p.lease),
            flags: pair.revision.as_ref().map_or(0, |r| r.flags),
        })
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_flags(&self, key: Option<&str>) -> u32 {
        self.normal_moments
            .pair(key)
            .and_then(|p| p.revision.as_ref())
            .map_or(0, |r| r.flags)
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_directory(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphNormalMoment]> {
        &self.normal_moments.directory
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_enabled(&self) -> bool {
        self.normal_moments.enabled
    }
}

#[cfg(test)]
impl super::super::TextureCache {
    pub(in crate::canvas_wgpu::scene) fn test_normal_moment_planes(
        &self,
        key: Option<&str>,
    ) -> Option<
        [(
            wgpu::Texture,
            crate::canvas_wgpu::resource_budget::ResourceLease,
        ); 2],
    > {
        self.normal_moments.pair(key).map(|pair| {
            pair.planes
                .each_ref()
                .map(|p| (p.texture.clone(), p.lease.clone()))
        })
    }
}
