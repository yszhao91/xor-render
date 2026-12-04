//! 首用/作者目录变化冷编译；同源材质库、资产摘要及森林原子组成资格。
use super::*;
use crate::canvas_scene::{CanvasHlodError, CanvasSceneSnapshot};
use crate::canvas_wgpu::CanvasRenderError;
use crate::canvas_wgpu::scene::hlod::{error, membership::HlodMembership};
use crate::production::{CompiledMaterialLibrary, RenderAssetSnapshot};

impl HlodSources {
    #[expect(
        clippy::too_many_arguments,
        reason = "未来Scene、资产、森林、世界证明和原费用句柄分别借用"
    )]
    pub(in crate::canvas_wgpu::scene::hlod) fn build(
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        library: &CompiledMaterialLibrary,
        membership: &HlodMembership,
        cache: Option<Arc<HlodCachedAssets>>,
        world: Option<&[bool]>,
        limit: u64,
        budget: &ResourceBudget,
    ) -> Result<Self, CanvasRenderError> {
        let cache = match cache {
            Some(cache) => Some(cache),
            None => match HlodAssetDigests::new(assets, library, limit) {
                Ok(cache) => {
                    let lease = charge(budget, cache.retained_bytes())?;
                    Some(Arc::new(HlodCachedAssets {
                        digests: cache,
                        _lease: lease,
                    }))
                }
                Err(CanvasHlodError::InvalidSource { .. }) => None,
                Err(e) => return Err(error::map(e)),
            },
        };
        let mut objects = HashMap::new();
        objects
            .try_reserve(scene.objects.len())
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("冷对象索引")))?;
        for object in &scene.objects {
            objects.insert(object.id.as_str(), object);
        }
        let tree = HlodProofTree::build(
            &scene.hlod_groups,
            |id| {
                let object = objects
                    .get(id)
                    .ok_or_else(|| CanvasHlodError::InvalidSource {
                        object_id: id.into(),
                        reason: "来源对象缺失",
                    })?;
                let cache = cache
                    .as_ref()
                    .ok_or_else(|| CanvasHlodError::InvalidSource {
                        object_id: id.into(),
                        reason: "来源资产不可证明",
                    })?;
                crate::production::hlod::cached_object_digest(
                    object,
                    assets,
                    library,
                    &cache.digests,
                    limit,
                )
            },
            limit,
        )
        .map_err(error::map)?;
        let mut expected = Vec::new();
        let mut incompatible = Vec::new();
        let mut counts = Vec::new();
        let mut members = HashMap::new();
        expected
            .try_reserve_exact(membership.groups.len())
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("预期摘要")))?;
        incompatible
            .try_reserve_exact(membership.groups.len())
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("层资格")))?;
        counts
            .try_reserve_exact(membership.groups.len())
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("交互资格")))?;
        let count = membership.groups.iter().map(|g| 1 + g.sources.len()).sum();
        members
            .try_reserve(count)
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("稀疏状态")))?;
        for (index, group) in membership.groups.iter().enumerate() {
            expected.push(match world {
                Some(world) => world
                    .get(index)
                    .copied()
                    .unwrap_or(false)
                    .then(|| tree.digest(index))
                    .flatten(),
                None => group.expected.map(|p| p.digest),
            });
            let proxy = group.proxy.and_then(|p| scene.objects.get(p));
            let layers = proxy.map(|p| (p.layers, p.lighting_layers));
            let mut invalid = proxy.is_none();
            let mut count = 0;
            for source in std::iter::once(group.proxy).chain(group.sources.iter().copied()) {
                if let Some(source) = source {
                    let object = &scene.objects[source];
                    invalid |= Some((object.layers, object.lighting_layers)) != layers;
                    let blocked = blocked(object);
                    count += u32::from(blocked);
                    members.insert(
                        source,
                        MemberStatus {
                            group: index,
                            id: object.id.clone(),
                            blocked,
                        },
                    );
                } else {
                    invalid = true;
                }
            }
            for &child in &group.children {
                let child = membership.groups[child]
                    .proxy
                    .and_then(|p| scene.objects.get(p));
                invalid |= child.map(|p| (p.layers, p.lighting_layers)) != layers;
            }
            incompatible.push(invalid);
            counts.push(count);
        }
        let mut own_counts = Vec::new();
        own_counts
            .try_reserve_exact(counts.len())
            .map_err(|_| error::map(CanvasHlodError::AllocationFailed("祖先交互目录")))?;
        own_counts.extend_from_slice(&counts);
        // 每成员只在所属组计一次，再沿最多32祖先传播；不做组×全成员扫描。
        for index in 0..membership.groups.len() {
            let mut parent = membership.groups[index].parent;
            while let Some(p) = parent {
                counts[p] += own_counts[index];
                incompatible[p] |= incompatible[index];
                parent = membership.groups[p].parent;
            }
        }
        // 上面的资格只在冷目录构建执行；稳定帧与Delta不借全对象迭代。
        let bytes = tree
            .retained_bytes()
            .saturating_add(
                expected.capacity() as u64 * std::mem::size_of::<Option<[u8; 32]>>() as u64,
            )
            .saturating_add(counts.capacity() as u64 * 4)
            .saturating_add(incompatible.capacity() as u64)
            .saturating_add(
                members.capacity() as u64 * std::mem::size_of::<(usize, MemberStatus)>() as u64,
            )
            .saturating_add(
                members
                    .values()
                    .map(|m| m.id.capacity() as u64)
                    .sum::<u64>(),
            );
        let lease = charge(budget, bytes)?;
        Ok(Self {
            _lease: lease,
            assets: cache,
            tree,
            expected,
            blocked: counts,
            incompatible,
            members,
        })
    }
}

fn charge(budget: &ResourceBudget, bytes: u64) -> Result<ResourceLease, CanvasRenderError> {
    let mut reservation = budget
        .reserve(bytes)
        .map_err(|e| super::super::owner::budget_error(e, bytes))?;
    reservation
        .lease(bytes)
        .map_err(|_| super::super::owner::overflow())
}
