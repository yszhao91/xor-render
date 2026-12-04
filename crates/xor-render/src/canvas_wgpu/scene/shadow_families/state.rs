//! 当前阴影族的实际owner；NoRender不新增资源或给旧图登记纯读。
use super::{
    ShadowFamiliesPlan,
    types::{ActiveFamily, ShadowFamilyLayout, ShadowFamilyRef},
};
use std::sync::Arc;

#[derive(Debug)]
pub(in crate::canvas_wgpu) struct ShadowFamilyState {
    pub(super) layouts: Arc<[ShadowFamilyLayout]>,
    pub(super) families: Vec<ActiveFamily>,
    pub(super) view_to_family: [Option<usize>; 16],
    pub(super) current_bytes: u64,
    pub(super) uniforms: Option<[super::super::shadow_cascades::uniforms::ShadowUniforms; 2]>,
}
impl Default for ShadowFamilyState {
    fn default() -> Self {
        Self {
            layouts: Arc::from([]),
            families: Vec::new(),
            view_to_family: [None; 16],
            current_bytes: 0,
            uniforms: None,
        }
    }
}
impl ShadowFamilyState {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn resource_layouts(&self) -> &[ShadowFamilyLayout] {
        &self.layouts
    }
    pub(in crate::canvas_wgpu) fn layout_key(&self) -> Arc<[ShadowFamilyLayout]> {
        self.layouts.clone()
    }
    pub(in crate::canvas_wgpu) fn current_bytes(&self) -> u64 {
        self.current_bytes
    }
    pub(in crate::canvas_wgpu) fn resource_count(&self) -> u32 {
        self.families.len() as u32
    }
    pub(in crate::canvas_wgpu) fn family_for_view(&self, slot: u32) -> ShadowFamilyRef<'_> {
        self.family(self.view_to_family[slot as usize].expect("有效view须消费同次阴影计划映射"))
    }
    pub(in crate::canvas_wgpu) fn families(&self) -> impl Iterator<Item = ShadowFamilyRef<'_>> {
        (0..self.families.len()).map(|index| self.family(index))
    }
    fn family(&self, index: usize) -> ShadowFamilyRef<'_> {
        let family = &self.families[index];
        let layout = &self.layouts[index];
        ShadowFamilyRef {
            view: &family.owner.view,
            lease: &family.owner.lease,
            representative_view: family.representative_view,
            resolution: layout.resolution,
            family_slot: index as u32,
            cascade_count: layout.cascade_count,
            layer_views: &family.owner.layer_views,
        }
    }
    pub(super) fn install(&mut self, plan: ShadowFamiliesPlan, families: Vec<ActiveFamily>) {
        self.current_bytes = plan.layouts.iter().map(|layout| layout.logical_bytes).sum();
        self.layouts = plan.layouts;
        self.families = families;
        self.view_to_family = plan.view_to_family;
    }
}
