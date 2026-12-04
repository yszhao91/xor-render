//! 冷阶段只为实际静态Surface来源建索引，纳入原CPU联合额度。
use super::super::mesh::SceneMeshAssetView;
use super::*;
use crate::{canvas_scene::CanvasSceneSnapshot, canvas_wgpu::CanvasRenderError};
use xor_math::spatial::{Bounds3, BvhBuildOptions, BvhBuildStrategy, SpatialIndexLimits};

impl ReferenceMeshes {
    /// 接原完整builder的逻辑网格之后、分页之前，沿原联合或分阶段CPU额度准入。
    pub(in crate::canvas_wgpu::scene) fn prepare_for_mesh(
        scene: &CanvasSceneSnapshot,
        assets: &SceneMeshAssetView<'_>,
        mesh: &super::super::mesh::SceneMesh,
    ) -> Result<Self, CanvasRenderError> {
        // 没有真实mesh消费者时保持旧路径，不能给primitive/line测试附加空额度。
        if !scene.objects.iter().any(|o| {
            o.keeps_render_geometry()
                && o.interaction_role.is_surface()
                && o.mesh_asset.is_some()
                && o.pick_triangles.is_empty()
                && o.pick_path.is_empty()
                && o.mesh_asset
                    .as_ref()
                    .and_then(|key| assets.meshes.get(key))
                    .is_some_and(|source| supported(source, assets))
        }) {
            return Ok(Self::default());
        }
        let available = if let Some(limit) = assets.joint_cpu_limit {
            let retained = super::super::cpu_preparation::mesh_capacity_bytes(mesh);
            check(retained, limit, "SceneCPU当前场景网格容量")?;
            limit - retained
        } else {
            // 同步入口沿用原各阶段上限；不能把逻辑网格/目录大小扣到分页或索引阶段。
            // 原SceneCPU profile存在时，上面的联合分支仍计入所有已驻留容量。
            assets.geometry_prepare_limit_bytes
        };
        Self::prepare(scene, assets, available)
    }

    pub(in crate::canvas_wgpu::scene) fn prepare(
        scene: &CanvasSceneSnapshot,
        assets: &SceneMeshAssetView<'_>,
        limit: u64,
    ) -> Result<Self, CanvasRenderError> {
        let mut result = Self::default();
        for object in scene.objects.iter().filter(|o| {
            o.keeps_render_geometry()
                && o.interaction_role.is_surface()
                && o.pick_triangles.is_empty()
                && o.pick_path.is_empty()
        }) {
            super::super::cpu_preparation::checkpoint(assets.cancel)?;
            let Some(key) = object.mesh_asset.as_deref() else {
                continue;
            };
            if result.entries.contains_key(key) {
                continue;
            }
            let Some(source) = assets.meshes.get(key) else {
                continue;
            };
            // 不认证动画/线/LOD的可见表面；查询Owner会明确Blocked，绝不猜基础shape。
            if !supported(source, assets) {
                continue;
            }
            let triangle_count = source.indices.len() / 3;
            let bounds_count = triangle_count.div_ceil(super::TRIANGLES_PER_BOUNDS);
            let peak =
                BoundsIndex3::median_build_capacity_bound(bounds_count).ok_or_else(overflow)?;
            let source_bytes = clone_directory_bound(source);
            let growth = if result.entries.len() == result.entries.capacity() {
                (result.entries.capacity() as u64)
                    .saturating_mul(2)
                    .saturating_add(1)
                    .max(4)
                    * (std::mem::size_of::<(String, ReferenceMesh)>() as u64 + 16)
            } else {
                0
            };
            check(
                result
                    .capacity_bytes()
                    .saturating_add(growth)
                    .saturating_add(source_bytes)
                    .saturating_add(peak),
                limit,
                "SceneCPU静态网格参考BVH及构建暂存",
            )?;
            result.entries.reserve(1);
            let triangles = source.indices.as_chunks::<3>().0;
            let mut bounds = Vec::with_capacity(bounds_count);
            for (group_slot, group) in triangles.chunks(super::TRIANGLES_PER_BOUNDS).enumerate() {
                if group_slot.is_multiple_of(1024) {
                    super::super::cpu_preparation::checkpoint(assets.cancel)?;
                }
                let point = |i| {
                    source
                        .vertices
                        .get(group[0][i] as usize)
                        .map(position)
                        .ok_or_else(overflow)
                };
                let first = [point(0)?, point(1)?, point(2)?];
                let mut min = first[0].min(first[1]).min(first[2]);
                let mut max = first[0].max(first[1]).max(first[2]);
                for triangle in &group[1..] {
                    for index in triangle {
                        let vertex = source
                            .vertices
                            .get(*index as usize)
                            .map(position)
                            .ok_or_else(overflow)?;
                        min = min.min(vertex);
                        max = max.max(vertex);
                    }
                }
                bounds.push(Bounds3::new(min, max).map_err(|_| overflow())?);
            }
            let bounds = BoundsIndex3::build_with_options(
                &bounds,
                BvhBuildOptions {
                    // 每项已含16个原三角形；一组一叶，避免再次放大精筛工作量。
                    max_leaf_size: 1,
                    strategy: BvhBuildStrategy::Median,
                },
                SpatialIndexLimits {
                    max_bounds: bounds_count,
                },
            )
            .map_err(|_| overflow())?;
            super::super::cpu_preparation::checkpoint(assets.cancel)?;
            let key = key.to_owned();
            let source = source.clone();
            result.entry_capacity_bytes = result
                .entry_capacity_bytes
                .saturating_add(key.capacity() as u64)
                .saturating_add(source_directory_bytes(&source))
                .saturating_add(bounds.capacity_bytes());
            result.entries.insert(
                key,
                ReferenceMesh {
                    source,
                    bounds,
                    triangle_count,
                },
            );
            check(
                result.capacity_bytes(),
                limit,
                "SceneCPU静态网格参考BVH常驻容量",
            )?;
        }
        Ok(result)
    }
}

fn supported(source: &RenderMeshAsset, assets: &SceneMeshAssetView<'_>) -> bool {
    source.animation.is_none()
        && !source.submeshes.is_empty()
        && source.submeshes.iter().all(|s| s.primitive.is_surface())
        && !(assets.lod_enabled && assets.lods.contains_key(&source.key))
}

// clone只保留字符串/子网格目录长度；Arc数据仍由原资产预算计费。
fn clone_directory_bound(source: &RenderMeshAsset) -> u64 {
    source.key.len() as u64 * 2
        + source.submeshes.len() as u64
            * std::mem::size_of::<crate::production::RenderSubmesh>() as u64
        + source
            .submeshes
            .iter()
            .filter_map(|s| s.default_material.as_ref())
            .map(|s| s.len() as u64)
            .sum::<u64>()
}

fn check(
    required_bytes: u64,
    max_bytes: u64,
    resource: &'static str,
) -> Result<(), CanvasRenderError> {
    if required_bytes > max_bytes {
        return Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource,
            required_bytes,
            max_bytes,
        });
    }
    Ok(())
}
fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneCpuPreparationInvalid {
        reason: "静态网格参考BVH容量或来源无效",
    }
}
