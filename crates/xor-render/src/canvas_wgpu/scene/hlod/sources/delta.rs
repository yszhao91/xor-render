//! 变化集合由原实例脏标记给出；摘要/交互沿同一稀疏反向目录传播。
use super::*;
use crate::canvas_scene::{CanvasHlodError, CanvasSceneSnapshot};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::hlod::{error, membership::HlodMembership},
};
use crate::production::{CompiledMaterialLibrary, RenderAssetSnapshot};
use std::collections::HashSet;

impl HlodSources {
    pub(in crate::canvas_wgpu::scene::hlod) fn plan_delta(
        &self,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        library: &CompiledMaterialLibrary,
        membership: &HlodMembership,
        indices: &HashSet<usize>,
        limit: u64,
    ) -> Result<SourceDelta, CanvasRenderError> {
        let count = indices
            .iter()
            .filter(|i| self.members.contains_key(i))
            .count();
        let mut hashes = Vec::new();
        let mut states = Vec::new();
        let mut changes = HashMap::<usize, i64>::new();
        hashes
            .try_reserve_exact(count)
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("对象摘要Delta")))?;
        states
            .try_reserve_exact(count)
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("交互Delta")))?;
        changes
            .try_reserve(count.saturating_mul(32))
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("祖先交互Delta")))?;
        for index in indices {
            let Some(member) = self.members.get(index) else {
                continue;
            };
            let object = scene.objects.get(*index).filter(|o| o.id == member.id);
            let value = match object.zip(self.assets.as_ref()) {
                Some((object, cache)) => match crate::production::hlod::cached_object_digest(
                    object,
                    assets,
                    library,
                    &cache.digests,
                    limit,
                ) {
                    Ok(hash) => Some(hash),
                    Err(CanvasHlodError::InvalidSource { .. }) => None,
                    Err(e) => return Err(error::map(e)),
                },
                None => None,
            };
            hashes.push((member.id.clone(), value));
            let blocked = object.is_none_or(super::blocked);
            states.push((*index, blocked));
            let difference = i64::from(blocked) - i64::from(member.blocked);
            let mut group = Some(member.group);
            while let Some(g) = group {
                *changes.entry(g).or_default() += difference;
                group = membership.groups[g].parent;
            }
        }
        let tree = self
            .tree
            .plan_delta(hashes.into_iter(), limit)
            .map_err(error::map)?;
        let mut blocked = Vec::new();
        blocked
            .try_reserve_exact(changes.len())
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("交互计数Delta")))?;
        for (g, n) in changes {
            let value = u32::try_from(i64::from(self.blocked[g]) + n).map_err(|_| {
                error::map(CanvasHlodError::InvalidSource {
                    object_id: "<hlod-delta>".into(),
                    reason: "交互计数不属于当前成员版本",
                })
            })?;
            blocked.push((g, value));
        }
        Ok(SourceDelta {
            tree,
            members: states,
            blocked,
        })
    }
    pub(in crate::canvas_wgpu::scene::hlod) fn commit_delta(&mut self, delta: SourceDelta) {
        self.tree.commit(delta.tree);
        for (source, value) in delta.members {
            self.members.get_mut(&source).expect("已验成员").blocked = value;
        }
        for (group, value) in delta.blocked {
            self.blocked[group] = value;
        }
    }
}
