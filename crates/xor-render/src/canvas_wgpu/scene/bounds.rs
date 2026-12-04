//! 实际局部网格到世界 AABB 的持久归并；只负责边界，不执行 HISM/可见性筛选。
use super::mesh::PrimitiveMeshes;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use crate::canvas_wgpu::{CanvasRenderError, object_transform};
use crate::production::RenderMeshAsset;
use std::collections::HashMap;

mod deformation;
mod delta;
mod geometry;
mod hlod;
mod hlod_tree;
mod hlod_view;
mod occlusion_certificate;
mod preview;
pub(super) use geometry::Aabb as SceneAabb;
pub(in crate::canvas_wgpu) use geometry::query_bounds;
#[cfg(test)]
use geometry::world_bounds_prepared;
use geometry::{Aabb, world_bounds};

type Pose = [[f32; 3]; 3];
fn pose(object: &CanvasSceneObject) -> Pose {
    [object.position, object.rotation_degrees, object.scale]
}
struct BoundRecord {
    id: String,
    local: Option<Aabb>,
    pose: Pose,
}

#[derive(Default)]
pub(super) struct SceneBounds {
    records: Vec<BoundRecord>,
    nodes: Vec<Option<Aabb>>,
    leaf_base: usize,
    id_capacity_bytes: usize,
    hlod_bounds: hlod_tree::HlodBoundsTree,
}
pub(super) struct BoundsChanges {
    writes: Vec<(usize, Pose, Option<Aabb>)>,
    local_writes: Vec<(usize, Option<Aabb>)>,
    hlod: Option<hlod_tree::HlodBoundsDelta>,
}

impl BoundsChanges {
    pub(super) fn empty() -> Self {
        Self {
            writes: Vec::new(),
            local_writes: Vec::new(),
            hlod: None,
        }
    }
    pub(super) fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }
    pub(super) fn len(&self) -> usize {
        self.writes.len()
    }
}

impl SceneBounds {
    #[cfg(test)]
    pub(super) fn build(
        scene: &CanvasSceneSnapshot,
        primitives: &PrimitiveMeshes,
        assets: &HashMap<String, RenderMeshAsset>,
    ) -> Result<Self, CanvasRenderError> {
        Self::build_with_lods(scene, primitives, assets, &HashMap::new())
    }

    /// 已获准所有层的局部AABB并集；后续Delta重用该局部边界，FullInstances也不退回base。
    pub(super) fn build_with_lods(
        scene: &CanvasSceneSnapshot,
        primitives: &PrimitiveMeshes,
        assets: &HashMap<String, RenderMeshAsset>,
        lods: &super::mesh::ResolvedMeshLods,
    ) -> Result<Self, CanvasRenderError> {
        let mut asset_bounds = HashMap::new();
        let primitive_bounds = [
            CanvasSceneShape::Cube,
            CanvasSceneShape::Sphere,
            CanvasSceneShape::Plane,
        ]
        .map(|shape| Aabb::from_points(primitives.get(shape).0.iter().map(|v| v.position)));
        let leaf_base = scene
            .objects
            .len()
            .max(1)
            .checked_next_power_of_two()
            .and_then(|count| count.checked_mul(2).map(|_| count))
            .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "CPU 边界节点",
                required_bytes: u64::MAX,
                max_bytes: usize::MAX as u64,
            })?;
        let mut result = Self {
            records: Vec::with_capacity(scene.objects.len()),
            nodes: vec![None; leaf_base * 2],
            leaf_base,
            id_capacity_bytes: 0,
            hlod_bounds: Default::default(),
        };
        for (index, object) in scene.objects.iter().enumerate() {
            let local = if !object.keeps_render_geometry() {
                None
            } else if let Some(asset) = object.mesh_asset.as_deref().and_then(|key| assets.get(key))
            {
                *asset_bounds.entry(asset.key.as_str()).or_insert_with(|| {
                    // Native1px的屏幕覆盖没有世界常量padding证明；保守Unknown，不误剔边缘。
                    if asset
                        .submeshes
                        .iter()
                        .any(|s| s.primitive.is_authored_line())
                    {
                        return None;
                    }

                    lods.get(&asset.key).map_or_else(
                        || Aabb::from_points(asset.vertices.iter().map(|vertex| vertex.position)),
                        |chain| Aabb::from_points(chain.local_bounds().into_iter()),
                    )
                })
            } else {
                primitive_bounds[match object.shape {
                    CanvasSceneShape::Cube => 0,
                    CanvasSceneShape::Sphere => 1,
                    CanvasSceneShape::Plane => 2,
                }]
            };
            // 动态源即使当前未播放也不借静态顶点盒作M2证明。
            let local = local.map(|mut bound| {
                if object
                    .mesh_asset
                    .as_deref()
                    .and_then(|key| assets.get(key))
                    .is_some_and(|a| a.animation.is_some())
                {
                    bound.occlusion_padding = None;
                }
                bound
            });
            let local = if let (Some(bound), Some(p)) = (local, object.wind.filter(|p| p.enabled)) {
                Some(super::wind::bounds::expanded(
                    bound,
                    super::wind::recipe::WindRecipe::new(p)?,
                )?)
            } else {
                local
            };
            result.nodes[leaf_base + index] = world_bounds(local, object)?;
            let id = object.id.clone();
            result.id_capacity_bytes += id.capacity();
            result.records.push(BoundRecord {
                id,
                local,
                pose: pose(object),
            });
        }
        for index in (1..leaf_base).rev() {
            result.nodes[index] = Aabb::merge(result.nodes[index * 2], result.nodes[index * 2 + 1]);
        }
        Ok(result)
    }

    /// 先准备整包；索引身份不一致交回完整装配，无效空间数值拒绝提交。
    #[cfg(test)]
    pub(super) fn plan_delta<'a>(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: impl IntoIterator<Item = &'a usize>,
    ) -> Result<Option<BoundsChanges>, CanvasRenderError> {
        self.plan_delta_impl(scene, indices, std::iter::empty())
    }

    /// 与实例计划共享世界矩阵；两个计划均只读，任何失败仍不提交缓存或 GPU 写入。
    pub(super) fn plan_delta_prepared(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: &[usize],
        transforms: impl Iterator<Item = (usize, [[f32; 4]; 4])> + Clone,
    ) -> Result<Option<BoundsChanges>, CanvasRenderError> {
        debug_assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
        debug_assert!({
            let mut previous = None;
            transforms.clone().all(|(source, _)| {
                let ordered = previous.is_none_or(|index| index < source);
                previous = Some(source);
                ordered
            })
        });
        self.plan_delta_impl(scene, indices, transforms)
    }

    /// O(k log N) 上界；祖先边界不变时提前停止。返回实际访问的归并节点数。
    pub(super) fn commit(&mut self, changes: BoundsChanges) -> u32 {
        let mut visited = 0_u32;
        if let Some(delta) = changes.hlod {
            self.hlod_bounds.commit(delta);
        }
        for (index, local) in changes.local_writes {
            self.records[index].local = local;
        }
        for (index, pose, bound) in changes.writes {
            self.records[index].pose = pose;
            let leaf = self.leaf_base + index;
            if self.nodes[leaf] == bound {
                continue;
            }
            self.nodes[leaf] = bound;
            let mut parent = leaf / 2;
            while parent > 0 {
                visited = visited.saturating_add(1);
                let next = Aabb::merge(self.nodes[parent * 2], self.nodes[parent * 2 + 1]);
                if self.nodes[parent] == next {
                    break;
                }
                self.nodes[parent] = next;
                parent /= 2;
            }
        }
        visited
    }

    pub(super) fn len(&self) -> usize {
        self.records.len()
    }

    pub(super) fn world_records(&self) -> impl Iterator<Item = (usize, &str, Option<SceneAabb>)> {
        self.records.iter().enumerate().map(|(index, record)| {
            (
                index,
                record.id.as_str(),
                self.nodes[self.leaf_base + index],
            )
        })
    }

    pub(super) fn changed_world_records<'a>(
        &'a self,
        changes: &'a BoundsChanges,
    ) -> impl Iterator<Item = (usize, Option<SceneAabb>)> + 'a {
        changes
            .writes
            .iter()
            .map(|(index, _, bound)| (*index, *bound))
    }

    pub(super) fn root(&self) -> Option<SceneAabb> {
        self.nodes.get(1).copied().flatten()
    }

    /// 空间拓扑/refit 按来源索引读取同一权威边界，不复制 N 规模的世界 AABB。
    pub(super) fn world_at(&self, source: usize) -> Option<SceneAabb> {
        self.nodes[self.leaf_base + source]
    }

    pub(super) fn capacity_bytes(&self) -> u64 {
        (self.nodes.capacity() * std::mem::size_of::<Option<Aabb>>()
            + self.records.capacity() * std::mem::size_of::<BoundRecord>()
            + self.id_capacity_bytes) as u64
            + self.hlod_bounds.capacity_bytes()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod affine_tests;

#[cfg(test)]
mod preview_tests;
