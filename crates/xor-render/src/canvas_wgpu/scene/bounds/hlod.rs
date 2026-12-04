//! 代理剔除边界来自同一来源树的真实并集；Delta和GPU HISM refit共同刷新。
use super::hlod_tree::HlodBoundsTree;
use super::{Aabb, BoundsChanges, SceneBounds};
use crate::canvas_wgpu::{CanvasRenderError, scene::hlod::membership::HlodMembership};

impl SceneBounds {
    pub(in crate::canvas_wgpu::scene) fn install_hlod_bounds(
        &mut self,
        membership: &HlodMembership,
        limit: u64,
    ) -> Result<(), CanvasRenderError> {
        if membership.groups.is_empty() {
            self.hlod_bounds = HlodBoundsTree::default();
            return Ok(());
        }
        let tree = HlodBoundsTree::build(membership, |source| self.world_at(source), limit)?;
        for (source, bound) in tree.proxy_bounds() {
            self.nodes[self.leaf_base + source] = bound;
        }
        for node in (1..self.leaf_base).rev() {
            self.nodes[node] = Aabb::merge(self.nodes[node * 2], self.nodes[node * 2 + 1]);
        }
        self.hlod_bounds = tree;
        Ok(())
    }
    pub(in crate::canvas_wgpu::scene) fn plan_hlod_bounds(
        &self,
        mut changes: BoundsChanges,
    ) -> Result<BoundsChanges, CanvasRenderError> {
        let (delta, proxies) = self.hlod_bounds.plan_delta(&changes.writes)?;
        changes
            .writes
            .try_reserve(proxies.len())
            .map_err(|_| super::hlod_tree::allocation())?;
        for (source, bound) in proxies {
            if let Some(write) = changes.writes.iter_mut().find(|w| w.0 == source) {
                write.2 = bound;
            } else {
                changes
                    .writes
                    .push((source, self.records[source].pose, bound));
            }
        }
        changes.writes.sort_unstable_by_key(|w| w.0);
        changes.hlod = Some(delta);
        Ok(changes)
    }
}
