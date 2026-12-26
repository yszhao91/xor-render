//! 按实际使用的资源记录访问，避免每个输入再遍历所有通道的附件和材质页。
use super::{AccessMode, PassDesc, PassId, ResourceId};
use std::collections::HashMap;

#[derive(Default)]
struct History {
    readers: Vec<PassId>,
    writers: Vec<PassId>,
}

#[derive(Default)]
pub(super) struct AccessIndex {
    // 内部连续 ID 直接索引。外部或预先引用的 ID 保留稀疏语义，不按裸 ID 扩容。
    local: Vec<History>,
    external: HashMap<ResourceId, History>,
}

impl AccessIndex {
    pub(super) fn declare(&mut self, id: ResourceId) {
        debug_assert_eq!(id.0, self.local.len() as u64 + 1);
        self.local
            .push(self.external.remove(&id).unwrap_or_default());
    }

    fn slot(&self, id: ResourceId) -> Option<usize> {
        let i = id.0.wrapping_sub(1);
        (i < self.local.len() as u64).then_some(i as usize)
    }

    fn history(&self, id: ResourceId) -> Option<&History> {
        match self.slot(id) {
            Some(i) => Some(&self.local[i]),
            None => self.external.get(&id),
        }
    }

    fn entry(&mut self, id: ResourceId) -> &mut History {
        match self.slot(id) {
            Some(i) => &mut self.local[i],
            None => self.external.entry(id).or_default(),
        }
    }

    /// 先取前驱，再登记本次访问。同一资源既读又写时，不能制造自身依赖。
    pub(super) fn register(&mut self, pass: &PassDesc) -> Vec<PassId> {
        let mut deps = Vec::new();
        for (resource, _) in &pass.inputs {
            if let Some(history) = self.history(*resource) {
                append(&mut deps, &history.writers);
            }
        }
        for (resource, _) in &pass.outputs {
            if let Some(history) = self.history(*resource) {
                append(&mut deps, &history.writers);
                append(&mut deps, &history.readers);
            }
        }
        for &(id, mode) in &pass.inputs {
            if matches!(mode, AccessMode::Read | AccessMode::ReadWrite) {
                record(&mut self.entry(id).readers, pass.id);
            }
        }
        for &(id, mode) in &pass.outputs {
            if matches!(mode, AccessMode::Write | AccessMode::ReadWrite) {
                record(&mut self.entry(id).writers, pass.id);
            }
        }
        deps
    }

    /// 声明顺序即版本顺序。即使资源描述晚于读写声明出现，也只能使用更早的写入。
    pub(super) fn initialized_before(&self, id: ResourceId, pass: PassId) -> bool {
        self.history(id)
            .and_then(|h| h.writers.first())
            .is_some_and(|p| p.0 < pass.0)
    }

    /// 已声明的依赖边维持原语义，仅影响后续查询和临时资源校验。
    pub(super) fn remove(&mut self, pass: &PassDesc) {
        for (id, _) in pass.inputs.iter().chain(&pass.outputs) {
            let history = self.entry(*id);
            history.writers.retain(|p| *p != pass.id);
            history.readers.retain(|p| *p != pass.id);
            if history.writers.is_empty() && history.readers.is_empty() {
                self.external.remove(id);
            }
        }
    }

    pub(super) fn clear(&mut self) {
        self.local.clear();
        self.external.clear();
    }
}

fn record(history: &mut Vec<PassId>, pass: PassId) {
    if history.last() != Some(&pass) {
        history.push(pass);
    }
}

fn append(deps: &mut Vec<PassId>, history: &[PassId]) {
    for &id in history {
        if !deps.contains(&id) {
            deps.push(id);
        }
    }
}
