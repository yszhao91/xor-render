//! 纯稀疏更新只触及变化对象及最多32层祖先，成功联合提交后才写CPU派生树。
use super::*;

impl HlodProofTree {
    pub(crate) fn plan_delta(
        &self,
        changes: impl ExactSizeIterator<Item = (String, Option<[u8; 32]>)>,
        limit: u64,
    ) -> Result<HlodProofDelta, CanvasHlodError> {
        let count = changes
            .len()
            .checked_mul(32 * 24)
            .ok_or_else(|| capacity(u64::MAX, limit))?;
        let bytes = (count as u64)
            .checked_mul(128)
            .ok_or_else(|| capacity(u64::MAX, limit))?;
        if bytes > limit {
            return Err(capacity(bytes, limit));
        }
        let mut delta = HlodProofDelta {
            writes: Vec::new(),
            index: HashMap::new(),
        };
        delta
            .writes
            .try_reserve_exact(count)
            .map_err(|_| CanvasHlodError::AllocationFailed("来源稀疏节点"))?;
        delta
            .index
            .try_reserve(count)
            .map_err(|_| CanvasHlodError::AllocationFailed("来源稀疏索引"))?;
        for (id, value) in changes {
            let Some(&(mut group, mut node)) = self.members.get(id.as_str()) else {
                continue;
            };
            let mut value = leaf(value);
            loop {
                delta.write(group, node, value);
                while node > 1 {
                    node /= 2;
                    value = branch(
                        delta.read(self, group, node * 2),
                        delta.read(self, group, node * 2 + 1),
                    );
                    delta.write(group, node, value);
                }
                let Some((parent, slot)) = self.groups[group].parent else {
                    break;
                };
                value = leaf(group_digest(&self.groups[group], value));
                group = parent;
                node = slot;
            }
        }
        Ok(delta)
    }
}
