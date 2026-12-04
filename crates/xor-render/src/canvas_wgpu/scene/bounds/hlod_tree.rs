//! 与来源森林同结构的边界归并；只更新变化叶和祖先，不扫描全部组成员。
mod build;
mod delta;
use super::{Aabb, SceneAabb};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct BoundNode {
    bounds: Option<SceneAabb>,
    unknown: u32,
}
struct BoundGroup {
    nodes: Vec<BoundNode>,
    base: usize,
    parent: Option<(usize, usize)>,
    proxy: Option<usize>,
}
#[derive(Default)]
pub(super) struct HlodBoundsTree {
    groups: Vec<BoundGroup>,
    sources: HashMap<usize, (usize, usize)>,
    limit: u64,
}
pub(super) struct HlodBoundsDelta {
    writes: Vec<(usize, usize, BoundNode)>,
    index: HashMap<(usize, usize), usize>,
}
impl HlodBoundsTree {
    pub(super) fn commit(&mut self, delta: HlodBoundsDelta) {
        for (group, node, value) in delta.writes {
            self.groups[group].nodes[node] = value;
        }
    }
    pub(super) fn proxy_bounds(&self) -> impl Iterator<Item = (usize, Option<SceneAabb>)> + '_ {
        self.groups
            .iter()
            .filter_map(|g| g.proxy.map(|source| (source, known(g.nodes[1]))))
    }
    pub(super) fn capacity_bytes(&self) -> u64 {
        (self.groups.capacity() * std::mem::size_of::<BoundGroup>()
            + self
                .groups
                .iter()
                .map(|g| g.nodes.capacity() * std::mem::size_of::<BoundNode>())
                .sum::<usize>()
            + self.sources.capacity() * (std::mem::size_of::<usize>() * 3)) as u64
    }
}
impl HlodBoundsDelta {
    fn read(&self, tree: &HlodBoundsTree, group: usize, node: usize) -> BoundNode {
        self.index
            .get(&(group, node))
            .map_or(tree.groups[group].nodes[node], |&index| {
                self.writes[index].2
            })
    }
    fn write(&mut self, group: usize, node: usize, value: BoundNode) {
        if let Some(&index) = self.index.get(&(group, node)) {
            self.writes[index].2 = value;
        } else {
            self.index.insert((group, node), self.writes.len());
            self.writes.push((group, node, value));
        }
    }
}
fn leaf(bounds: Option<SceneAabb>) -> BoundNode {
    let bounds = bounds.filter(|b| {
        b.minimum.into_iter().chain(b.maximum).all(f32::is_finite)
            && (0..3).all(|i| b.minimum[i] <= b.maximum[i])
    });
    BoundNode {
        bounds,
        unknown: u32::from(bounds.is_none()),
    }
}
fn branch(a: BoundNode, b: BoundNode) -> BoundNode {
    BoundNode {
        bounds: Aabb::merge(a.bounds, b.bounds),
        unknown: a.unknown + b.unknown,
    }
}
fn known(node: BoundNode) -> Option<SceneAabb> {
    (node.unknown == 0)
        .then_some(node.bounds)
        .flatten()
        .map(|mut b| {
            b.occlusion_padding = None;
            b
        })
}
pub(super) fn allocation() -> crate::canvas_wgpu::CanvasRenderError {
    crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_hlod".into(),
        reason: "HLOD稀疏边界目录分配失败",
    }
}
