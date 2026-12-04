//! 有界来源树：对象小摘要改动只更新叶到根；资产内容不在此热路径扫描。
mod build;
#[cfg(any(feature = "wgpu-backend", test))]
mod update;
use crate::canvas_scene::{CanvasHlodError, CanvasHlodGroup};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProofNode {
    digest: [u8; 32],
    invalid: u32,
}
pub(crate) struct ProofGroup {
    config: [u8; 32],
    nodes: Vec<ProofNode>,
    base: usize,
    parent: Option<(usize, usize)>,
}
/// 只持派生摘要及稀疏反向索引；不持第二份 Scene/资产内容。
pub(crate) struct HlodProofTree {
    groups: Vec<ProofGroup>,
    members: HashMap<String, (usize, usize)>,
}
#[cfg(any(feature = "wgpu-backend", test))]
pub(crate) struct HlodProofDelta {
    writes: Vec<(usize, usize, ProofNode)>,
    index: HashMap<(usize, usize), usize>,
}
impl HlodProofTree {
    /// 已分配小目录的逻辑容量；不等同HashMap分配器/RSS或GPU字节。
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn retained_bytes(&self) -> u64 {
        let groups = self.groups.capacity() as u64 * std::mem::size_of::<ProofGroup>() as u64;
        let nodes = self
            .groups
            .iter()
            .map(|g| g.nodes.capacity() as u64 * std::mem::size_of::<ProofNode>() as u64)
            .sum::<u64>();
        let members =
            self.members.capacity() as u64 * std::mem::size_of::<(String, (usize, usize))>() as u64;
        groups
            .saturating_add(nodes)
            .saturating_add(members)
            .saturating_add(
                self.members
                    .keys()
                    .map(|s| s.capacity() as u64)
                    .sum::<u64>(),
            )
    }
    pub(crate) fn digest(&self, group: usize) -> Option<[u8; 32]> {
        self.groups
            .get(group)
            .and_then(|g| group_digest(g, g.nodes[1]))
    }
    #[cfg(any(feature = "wgpu-backend", test))]
    pub(crate) fn planned_digest(&self, delta: &HlodProofDelta, group: usize) -> Option<[u8; 32]> {
        self.groups
            .get(group)
            .and_then(|g| group_digest(g, delta.read(self, group, 1)))
    }
    #[cfg(any(feature = "wgpu-backend", test))]
    pub(crate) fn commit(&mut self, delta: HlodProofDelta) {
        for (group, node, value) in delta.writes {
            self.groups[group].nodes[node] = value;
        }
    }
}
#[cfg(any(feature = "wgpu-backend", test))]
impl HlodProofDelta {
    fn read(&self, tree: &HlodProofTree, group: usize, node: usize) -> ProofNode {
        self.index
            .get(&(group, node))
            .map_or(tree.groups[group].nodes[node], |&i| self.writes[i].2)
    }
    fn write(&mut self, group: usize, node: usize, value: ProofNode) {
        if let Some(&i) = self.index.get(&(group, node)) {
            self.writes[i].2 = value;
        } else {
            self.index.insert((group, node), self.writes.len());
            self.writes.push((group, node, value));
        }
    }
}
fn group_digest(group: &ProofGroup, root: ProofNode) -> Option<[u8; 32]> {
    (root.invalid == 0).then(|| hash(3, &group.config, &root.digest))
}
fn hash(domain: u8, a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"XOR_HLOD_STATIC_SOURCE_1_MERKLE");
    hash.update([domain]);
    hash.update(a);
    hash.update(b);
    hash.finalize().into()
}
fn leaf(value: Option<[u8; 32]>) -> ProofNode {
    ProofNode {
        digest: hash(1, &value.unwrap_or([0; 32]), &[0; 32]),
        invalid: u32::from(value.is_none()),
    }
}
fn branch(a: ProofNode, b: ProofNode) -> ProofNode {
    ProofNode {
        digest: hash(2, &a.digest, &b.digest),
        invalid: a.invalid + b.invalid,
    }
}
fn capacity(required: u64, limit: u64) -> CanvasHlodError {
    CanvasHlodError::CapacityExceeded {
        resource: "来源Merkle工作",
        required,
        limit,
    }
}
