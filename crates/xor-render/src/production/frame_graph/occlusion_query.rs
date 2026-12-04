//! M2当前帧实际HZB/参数目录；不持第二份Scene、view或GPU资源权威。
mod access;
pub(super) use access::extend as extend_for_spatial_coarse;
mod api;
mod compilation;
mod validation;
use std::sync::Arc;
/// 与实际M1同账本的R32Float全mip分配。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcclusionQueryGraphTexture {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub extent: [u32; 2],
    pub mip_count: u32,
}
/// actual output_slot与producer ordinal分别保留，不能把过滤CAD后的下标冒充slot。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcclusionQueryGraphView {
    pub output_slot: u32,
    pub producer_ordinal: u32,
    pub rect: [u32; 4],
    pub source: OcclusionQueryGraphTexture,
}
/// 不可变96B行、按device alignment排列的真实16槽slab。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcclusionQueryGraphUniform {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub stride: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OcclusionQueryGraphLayout {
    views: Vec<OcclusionQueryGraphView>,
    uniform: Option<OcclusionQueryGraphUniform>,
}
impl OcclusionQueryGraphLayout {
    pub fn new(
        views: Vec<OcclusionQueryGraphView>,
        uniform: OcclusionQueryGraphUniform,
    ) -> Result<Self, super::ProductionGraphError> {
        let value = Self {
            views,
            uniform: Some(uniform),
        };
        validation::validate(&value)?;
        Ok(value)
    }
    pub fn enabled(&self) -> bool {
        self.uniform.is_some()
    }
    pub fn views(&self) -> &[OcclusionQueryGraphView] {
        &self.views
    }
    pub fn uniform(&self) -> Option<OcclusionQueryGraphUniform> {
        self.uniform
    }
}
