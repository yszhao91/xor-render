//! 动态结果只替换同版实际VB，索引页和静态usage维持原合同。
use super::types::{AdmittedGeometryPagesPlan, GeometryPages, PlannedPage};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::skinning::owners::SkinResources};
use std::sync::Arc;
impl GeometryPages {
    pub(in crate::canvas_wgpu::scene) fn set_skinning(
        &mut self,
        resources: Option<Arc<SkinResources>>,
    ) {
        self.skinning = resources;
    }
    pub(in crate::canvas_wgpu::scene) fn skin_rest(
        &self,
        slot: usize,
    ) -> (&wgpu::Buffer, &ResourceLease) {
        let page = &self.pages[slot];
        assert!(page.dynamic);
        (&page.vertices, &page.leases[0])
    }
    pub(in crate::canvas_wgpu::scene) fn skin_rest_lease(&self, slot: usize) -> &ResourceLease {
        &self.pages[slot].leases[0]
    }
    pub(in crate::canvas_wgpu::scene) fn has_skin_page(&self, slot: usize) -> bool {
        self.skinning
            .as_ref()
            .is_some_and(|s| s.pages.get(slot).is_some_and(Option::is_some))
    }
}
impl AdmittedGeometryPagesPlan {
    pub(in crate::canvas_wgpu::scene) fn skin_rest_lease(&self, slot: usize) -> &ResourceLease {
        match &self.pages[slot] {
            PlannedPage::Reuse(p) => &p.leases[0],
            PlannedPage::Create { leases, .. } => &leases[0],
        }
    }
}
