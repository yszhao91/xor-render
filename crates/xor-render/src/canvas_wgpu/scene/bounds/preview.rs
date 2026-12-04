//! Delta先稀疏预览未来根；不改变当前树/pose，不扫描或克隆N规模节点。
use super::{Aabb, BoundsChanges, SceneAabb, SceneBounds};
use std::collections::HashMap;

impl SceneBounds {
    /// 每条最多logN祖先；后写的兄弟必须读取前条overlay，不能漏两侧同时变化。
    pub(in crate::canvas_wgpu::scene) fn preview_root(
        &self,
        changes: &BoundsChanges,
    ) -> Option<SceneAabb> {
        if changes.is_empty() {
            return self.root();
        }
        let mut overlay = HashMap::<usize, Option<Aabb>>::new();
        for &(source, _, bound) in &changes.writes {
            let leaf = self.leaf_base + source;
            let old = overlay.get(&leaf).copied().unwrap_or(self.nodes[leaf]);
            if old == bound {
                continue;
            }
            overlay.insert(leaf, bound);
            let mut parent = leaf / 2;
            while parent > 0 {
                let left = overlay
                    .get(&(parent * 2))
                    .copied()
                    .unwrap_or(self.nodes[parent * 2]);
                let right = overlay
                    .get(&(parent * 2 + 1))
                    .copied()
                    .unwrap_or(self.nodes[parent * 2 + 1]);
                let next = Aabb::merge(left, right);
                let previous = overlay.get(&parent).copied().unwrap_or(self.nodes[parent]);
                if previous == next {
                    break;
                }
                overlay.insert(parent, next);
                parent /= 2;
            }
        }
        overlay.get(&1).copied().unwrap_or_else(|| self.root())
    }
}
