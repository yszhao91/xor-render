//! 静态页允许换位，完整CPU字节相同才复用实际owner；改动整页COW，旧命令不读到新内容。
use super::types::{AdmittedGeometryPagesPlan, GeometryPageCapacity, GeometryPages, PlannedPage};
use super::validation::{check_limits, describe};
use crate::canvas_wgpu::{
    scene::{
        mesh::GeometryCpuPage,
        resources::{geometry_budget, scene_upload::SceneResourceBase},
    },
    CanvasRenderError,
};
use std::sync::Arc;

impl GeometryPages {
    /// current_cpu必须来自本目录同版SceneMesh；恢复禁止复用未知GPU内容。
    pub(in crate::canvas_wgpu::scene) fn plan(
        &self,
        limits: &wgpu::Limits,
        current_cpu: &[GeometryCpuPage],
        next_cpu: &[GeometryCpuPage],
        base: SceneResourceBase,
    ) -> Result<AdmittedGeometryPagesPlan, CanvasRenderError> {
        u32::try_from(next_cpu.len()).map_err(|_| geometry_budget::overflow())?;
        let recovery = base == SceneResourceBase::AuthoritativeRebuild;
        let empty = next_cpu.is_empty();
        let seed = GeometryPageCapacity {
            vertices: 4,
            indices: 4,
        };
        check_limits(limits, seed)?;
        let mut descriptions = Vec::with_capacity(next_cpu.len());
        let mut new_bytes = if recovery { 8_u64 } else { 0 };
        let mut staging_bytes = 0_u64;
        // 首尾坐标和规模只缩小候选范围，碰撞时仍逐字节验证。动态页只允许原位复用。
        let signature = |p: &GeometryCpuPage| {
            let first = p.vertices.first()?.position.map(f32::to_bits);
            let last = p.vertices.last()?.position.map(f32::to_bits);
            p.source_vertices
                .is_none()
                .then_some((p.vertices.len(), p.indices.len(), first, last))
        };
        let mut candidates = std::collections::HashMap::new();
        if !recovery && !empty {
            for (index, page) in current_cpu.iter().enumerate() {
                if let Some(key) = signature(page) {
                    candidates.insert(key, index);
                }
            }
        }
        let mut claimed = vec![false; current_cpu.len()];
        for (slot, next) in next_cpu.iter().enumerate() {
            let (capacity, used) = describe(limits, next)?;
            let moved = signature(next).and_then(|key| candidates.get(&key).copied());
            let reuse = std::iter::once(slot)
                .chain(moved.filter(|i| *i != slot))
                .find(|&old| {
                    !recovery
                        && current_cpu.get(old).is_some_and(|current| {
                            !claimed[old]
                                && same_bytes(current, next)
                                && self.pages.get(old).is_some_and(|gpu| {
                                    gpu.used == used
                                        && gpu.dynamic == next.source_vertices.is_some()
                                        && gpu.vertices.size() == capacity.vertices
                                        && gpu.indices.size() == capacity.indices
                                })
                        })
                });
            if let Some(index) = reuse {
                claimed[index] = true;
            } else {
                new_bytes = geometry_budget::sum([new_bytes, capacity.vertices, capacity.indices])?;
                if !next.positions.is_empty() {
                    // 尾部位置独立写入，其数据已计入 IB，另计一次暂存对齐。
                    staging_bytes = geometry_budget::sum([staging_bytes, 8])?;
                }
                for bytes in used.into_iter().filter(|bytes| *bytes != 0) {
                    staging_bytes = geometry_budget::sum([staging_bytes, bytes, 8])?;
                }
            }
            descriptions.push((reuse, capacity, used));
        }
        // 空目录仍持一页真实4B种子；普通empty替换也不能在commit隐式创建未准入资源。
        let reuse_empty =
            empty && !recovery && self.pages.len() == 1 && self.pages[0].used == [0, 0];
        if empty && !recovery && !reuse_empty {
            new_bytes = geometry_budget::sum([new_bytes, 8])?;
        }
        let mut reservation = geometry_budget::reserve(&self.budget, new_bytes)?;
        let mut pair = |capacity: GeometryPageCapacity| {
            Ok::<_, CanvasRenderError>([
                reservation
                    .lease(capacity.vertices)
                    .map_err(|_| geometry_budget::overflow())?,
                reservation
                    .lease(capacity.indices)
                    .map_err(|_| geometry_budget::overflow())?,
            ])
        };
        let recovery_seeds = recovery.then(|| pair(seed)).transpose()?;
        let mut pages = Vec::with_capacity(next_cpu.len().max(1));
        let mut capacities = Vec::with_capacity(next_cpu.len().max(1));
        for (slot, (reuse, capacity, used)) in descriptions.into_iter().enumerate() {
            pages.push(if let Some(index) = reuse {
                PlannedPage::Reuse(self.pages[index].clone())
            } else {
                PlannedPage::Create {
                    capacity,
                    used,
                    leases: pair(capacity)?,
                    dynamic: next_cpu[slot].source_vertices.is_some(),
                }
            });
            capacities.push(capacity);
        }
        if empty {
            capacities.push(seed);
            if !recovery {
                pages.push(if reuse_empty {
                    PlannedPage::Reuse(self.pages[0].clone())
                } else {
                    PlannedPage::Create {
                        capacity: seed,
                        used: [0, 0],
                        leases: pair(seed)?,
                        dynamic: false,
                    }
                });
            }
        }
        debug_assert_eq!(reservation.remaining_bytes(), 0);
        let capacities = if capacities.as_slice() == &self.capacities[..] {
            self.capacities.clone()
        } else {
            Arc::from(capacities)
        };
        Ok(AdmittedGeometryPagesPlan {
            budget: self.budget.clone(),
            pages,
            capacities,
            recovery_seeds,
            staging_bytes,
            empty,
        })
    }
}

pub(super) fn same_bytes(left: &GeometryCpuPage, right: &GeometryCpuPage) -> bool {
    bytemuck::cast_slice::<_, u8>(&left.vertices) == bytemuck::cast_slice::<_, u8>(&right.vertices)
        && bytemuck::cast_slice::<_, u8>(&left.positions)
            == bytemuck::cast_slice::<_, u8>(&right.positions)
        && left.indices == right.indices
        && left.source_vertices == right.source_vertices
}

impl AdmittedGeometryPagesPlan {
    pub(in crate::canvas_wgpu::scene) fn capacities(&self) -> &[GeometryPageCapacity] {
        &self.capacities
    }

    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> u64 {
        self.staging_bytes
    }

    pub(in crate::canvas_wgpu::scene) fn layout(&self) -> &Arc<[GeometryPageCapacity]> {
        &self.capacities
    }
}
