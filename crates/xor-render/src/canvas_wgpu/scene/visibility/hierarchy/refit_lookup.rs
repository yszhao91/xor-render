//! 大变化包使用紧凑来源目录；小包不分配N规模目录，也不复制全量世界边界。
use crate::canvas_wgpu::scene::bounds::SceneAabb;
use std::collections::HashMap;

pub(super) enum ChangedBounds {
    Sparse(HashMap<usize, Option<SceneAabb>>),
    Dense {
        slots: Vec<u32>,
        values: Vec<(usize, Option<SceneAabb>)>,
    },
}

impl ChangedBounds {
    /// 目录0表示未变化，序号+1表示变化；Some(None)必须区别于未变化来源。
    pub(super) fn new(
        sources: usize,
        count: usize,
        changed: impl Iterator<Item = (usize, Option<SceneAabb>)>,
    ) -> Self {
        if count < 256.max(sources.div_ceil(16)) || sources > u32::MAX as usize {
            return Self::Sparse(changed.collect());
        }
        let mut slots = vec![0; sources];
        let mut values = Vec::with_capacity(count);
        for (source, bound) in changed {
            values.push((source, bound));
            slots[source] = u32::try_from(values.len()).expect("变化来源数已受u32范围预检");
        }
        Self::Dense { slots, values }
    }

    pub(super) fn for_each_source(&self, mut visit: impl FnMut(usize)) {
        match self {
            Self::Sparse(changed) => changed.keys().copied().for_each(visit),
            Self::Dense { values, .. } => values.iter().for_each(|&(source, _)| visit(source)),
        }
    }

    pub(super) fn get(&self, source: usize) -> Option<Option<SceneAabb>> {
        match self {
            Self::Sparse(changed) => changed.get(&source).copied(),
            Self::Dense { slots, values } => {
                let slot = slots[source];
                (slot != 0).then(|| values[slot as usize - 1].1)
            }
        }
    }

    /// 仅计本分支两Vec实际容量；小包HashMap未计量，不把0解释为零内存。
    pub(super) fn dense_capacity_bytes(&self) -> u64 {
        match self {
            Self::Sparse(_) => 0,
            Self::Dense { slots, values } => {
                (slots.capacity() * std::mem::size_of::<u32>()
                    + values.capacity() * std::mem::size_of::<(usize, Option<SceneAabb>)>())
                    as u64
            }
        }
    }
}

#[cfg(test)]
mod tests;
