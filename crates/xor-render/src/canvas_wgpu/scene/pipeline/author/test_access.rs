//! 借原单程序Owner观测身份，不延长测量之外的租约寿命。
use super::*;
use crate::canvas_wgpu::scene::material_programs::AuthorRasterRole;

pub(in crate::canvas_wgpu::scene) struct TestAuthorOwner {
    pub domain: u8,
    pub family: usize,
    pub raster: u8,
    pub role: u8,
    pub selected: Vec<[u8; 32]>,
    pub owner: Arc<AuthorProgramOwner>,
}
impl AuthorPrograms {
    /// CPU可在NoRender提交新mesh；此值只观察真正发布的GPU作者目录。
    pub(in crate::canvas_wgpu::scene) fn test_catalog_digest(&self) -> Option<[u8; 32]> {
        self.catalog_digest
    }

    pub(in crate::canvas_wgpu::scene) fn test_identified_owners(&self) -> Vec<TestAuthorOwner> {
        self.variants
            .iter()
            .map(|(key, f)| TestAuthorOwner {
                domain: if key.controlled { 1 } else { 2 },
                family: key.family,
                raster: key.raster,
                role: match key.role {
                    AuthorRasterRole::Direct => 0,
                    AuthorRasterRole::Visible => 1,
                    AuthorRasterRole::Transparent => 2,
                },
                selected: vec![key.program],
                owner: f.owner.clone(),
            })
            .collect()
    }
}
