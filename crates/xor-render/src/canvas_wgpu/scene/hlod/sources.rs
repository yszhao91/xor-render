//! 派生来源资格：资产摘要只在原冷移交换版，普通Delta只更新对象小摘要。
mod build;
mod delta;
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};
#[cfg(test)]
use crate::canvas_wgpu::scene::MAX_VIEWPORTS;
use crate::production::hlod::{HlodAssetDigests, HlodProofDelta, HlodProofTree};
use std::{collections::HashMap, sync::Arc};

pub(super) struct MemberStatus {
    pub(super) group: usize,
    pub(super) id: String,
    pub(super) blocked: bool,
}
pub(super) struct HlodCachedAssets {
    pub(super) digests: HlodAssetDigests,
    _lease: ResourceLease,
}
pub(super) struct HlodSources {
    _lease: ResourceLease,
    pub(super) assets: Option<Arc<HlodCachedAssets>>,
    pub(super) tree: HlodProofTree,
    pub(super) expected: Vec<Option<[u8; 32]>>,
    pub(super) blocked: Vec<u32>,
    pub(super) incompatible: Vec<bool>,
    pub(super) members: HashMap<usize, MemberStatus>,
}
pub(super) struct SourceDelta {
    pub(super) tree: HlodProofDelta,
    pub(super) members: Vec<(usize, bool)>,
    pub(super) blocked: Vec<(usize, u32)>,
}
pub(super) enum SourceUpdate {
    Keep,
    Clear,
    Replace(Box<HlodSources>),
    Delta(SourceDelta),
}
impl SourceUpdate {
    pub(super) fn view<'a>(&'a self, current: Option<&'a HlodSources>) -> Option<&'a HlodSources> {
        match self {
            Self::Replace(next) => Some(next),
            Self::Clear => None,
            _ => current,
        }
    }
    pub(super) fn eligible(&self, sources: &HlodSources, group: usize) -> bool {
        let current = match self {
            Self::Delta(delta) => sources.tree.planned_digest(&delta.tree, group),
            _ => sources.tree.digest(group),
        };
        let blocked = match self {
            Self::Delta(delta) => delta
                .blocked
                .iter()
                .find(|(g, _)| *g == group)
                .map_or(sources.blocked[group], |(_, v)| *v),
            _ => sources.blocked[group],
        };
        !sources.incompatible[group]
            && blocked == 0
            && current.is_some()
            && current == sources.expected[group]
    }
}
pub(super) fn blocked(object: &crate::canvas_scene::CanvasSceneObject) -> bool {
    !object.visible
        || !object.renderable
        || object.selected
        || object.hovered
        || object.scale.contains(&0.)
}
// 明确固定16视图，不能用用户ID直接shift或按可见对象分配历史。
#[cfg(test)]
pub(super) const VIEW_BITS: u32 = (1u32 << MAX_VIEWPORTS) - 1;

impl HlodSources {
    pub(super) fn retained_bytes(&self) -> u64 {
        self._lease.bytes() + self.assets.as_ref().map_or(0, |a| a._lease.bytes())
    }
}
