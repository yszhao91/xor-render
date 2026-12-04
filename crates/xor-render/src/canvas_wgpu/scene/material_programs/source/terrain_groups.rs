//! 按本消费者可达节点的真实输入归组；每组在首个节点处求值，后续节点仅引用其通道。
use std::collections::BTreeMap;
use xor_asset::{CompiledMaterialGraph, MaterialGraphOperation as Op};

#[derive(Clone, Copy)]
pub(super) struct Group {
    pub first: usize,
    pub slots: u8,
}

pub(super) fn plan(graph: &CompiledMaterialGraph, reachable: &[bool]) -> Vec<Option<Group>> {
    if !graph.terrain_sampling().is_stochastic() {
        return Vec::new();
    }
    let key = |op: &Op| match op {
        Op::TerrainSample {
            weights,
            meters_per_tile,
            gutter_fraction,
            slot,
        } if slot.ordinal() < 3 => Some((
            (*weights, *meters_per_tile, gutter_fraction.to_bits()),
            slot.ordinal(),
        )),
        _ => None,
    };
    let mut groups = BTreeMap::new();
    for (node, op) in graph.instructions().iter().enumerate() {
        if !reachable[node] {
            continue;
        }
        if let Some((key, slot)) = key(&op.operation) {
            let group = groups.entry(key).or_insert(Group {
                first: node,
                slots: 0,
            });
            group.slots |= 1 << slot;
        }
    }
    graph
        .instructions()
        .iter()
        .map(|op| {
            let (key, _) = key(&op.operation)?;
            groups
                .get(&key)
                .copied()
                .filter(|g| g.slots.count_ones() > 1)
        })
        .collect()
}
