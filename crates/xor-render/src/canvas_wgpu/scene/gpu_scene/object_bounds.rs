//! 对象槽位对应的保守世界 AABB；Gizmo 无边界时保持可见，不错误剔除工具。
use super::super::bounds::{BoundsChanges, SceneAabb, SceneBounds};
use super::buffers::{TableBase, TablePatch};
use super::identity::ObjectKey;
use super::{GpuSceneTables, ObjectSlots, StorageTable, TablePlan, TableUpload};
use crate::canvas_wgpu::{uploads::FrameUploads, CanvasRenderError};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(super) struct ObjectBounds {
    center: [f32; 4],
    extent: [f32; 4],
}

impl From<Option<SceneAabb>> for ObjectBounds {
    fn from(bound: Option<SceneAabb>) -> Self {
        let Some(bound) = bound else {
            return Self::default();
        };
        let mut result = Self::default();
        // 先折半再加减，有限大坐标/跨度不能在中间结果溢出为 Inf。
        for axis in 0..3 {
            result.center[axis] = bound.minimum[axis] * 0.5 + bound.maximum[axis] * 0.5;
            result.extent[axis] = bound.maximum[axis] * 0.5 - bound.minimum[axis] * 0.5;
        }
        result.center[3] = 1.0;
        // 补上min/max→center/extent的实际缩窄；原xyz不变，M2只读保留w。
        result.extent[3] = bound
            .occlusion_padding
            .map_or(-1.0, |error| {
                let packing = (0..3)
                    .map(|axis| {
                        let lo = f64::from(result.center[axis]) - f64::from(result.extent[axis]);
                        let hi = f64::from(result.center[axis]) + f64::from(result.extent[axis]);
                        (lo - f64::from(bound.minimum[axis]))
                            .max(f64::from(bound.maximum[axis]) - hi)
                    })
                    .fold(0.0_f64, f64::max);
                (f64::from(error) + packing.max(0.0)).max(f64::from(f32::MIN_POSITIVE)) as f32
            })
            .next_up();
        result
    }
}

/// 来源序号到当前对象槽位的派生映射；与边界表在同一预检计划内替换。
/// 不另持久化业务身份；结构重排/删增/命名域切换都从 ObjectSlots 重新生成。
pub(super) struct BoundsTable {
    pub(super) table: StorageTable<ObjectBounds>,
    source_slots: Vec<u32>,
}

pub(super) struct BoundsPlan {
    pub(super) table: TablePlan<ObjectBounds>,
    pub(super) source_slots: Vec<u32>,
}

pub(super) struct BoundsBase<'a> {
    table: TableBase<'a, ObjectBounds>,
}

impl BoundsPlan {
    pub(super) fn staging_bytes(&self) -> Result<u64, CanvasRenderError> {
        self.table.staging_bytes()
    }
}

impl BoundsBase<'_> {
    pub(super) fn initial() -> Self {
        Self {
            table: TableBase::initial("Xor object world bounds"),
        }
    }

    pub(super) fn plan(
        &self,
        limits: &wgpu::Limits,
        identities: &ObjectSlots,
        bounds: &SceneBounds,
    ) -> Result<BoundsPlan, CanvasRenderError> {
        let mut values = vec![ObjectBounds::default(); identities.metadata.len()];
        let mut source_slots = Vec::with_capacity(bounds.len());
        for (source, id, bound) in bounds.world_records() {
            let slot = identities.keys[&ObjectKey::Object(id.into())].slot;
            assert_eq!(source, source_slots.len());
            source_slots.push(slot);
            values[slot as usize] = bound.into();
        }
        Ok(BoundsPlan {
            table: self.table.plan(limits, values)?,
            source_slots,
        })
    }
}

impl BoundsTable {
    pub(super) fn rows(&self) -> u64 {
        self.table.values.len() as u64
    }

    pub(super) fn new(
        device: &wgpu::Device,
        lease: crate::canvas_wgpu::resource_budget::ResourceLease,
    ) -> Self {
        Self {
            table: StorageTable::new(device, "Xor object world bounds", lease),
            source_slots: Vec::new(),
        }
    }

    pub(super) fn base(&self) -> BoundsBase<'_> {
        BoundsBase {
            table: self.table.base(),
        }
    }

    pub(super) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: BoundsPlan,
        replacement: Option<crate::canvas_wgpu::resource_budget::ResourceLease>,
    ) -> TableUpload {
        let result = self
            .table
            .commit(device, encoder, uploads, plan.table, replacement);
        self.source_slots = plan.source_slots;
        result
    }

    pub(super) fn cpu_capacity_bytes(&self) -> usize {
        self.table.values.capacity() * 32 + self.source_slots.capacity() * 4
    }

    fn update(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        writes: impl Iterator<Item = (usize, Option<SceneAabb>)>,
    ) -> TableUpload {
        // 来源一致性已由 SceneBounds/PersistentInstances 验证；Delta 不复制字符串或哈希查身份。
        let mut updates = writes
            .filter_map(|(source, bound)| {
                let slot = self.source_slots[source] as usize;
                let value = ObjectBounds::from(bound);
                (self.table.values[slot] != value).then_some((slot, value))
            })
            .collect::<Vec<_>>();
        updates.sort_unstable_by_key(|(slot, _)| *slot);
        self.table
            .update(encoder, uploads, TablePatch::new(updates))
    }
}

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn bounds_buffer(&self) -> Option<&wgpu::Buffer> {
        self.bounds.as_ref().map(|bounds| &bounds.table.buffer)
    }

    fn update_bounds(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        writes: impl Iterator<Item = (usize, Option<SceneAabb>)>,
    ) -> TableUpload {
        self.bounds
            .as_mut()
            .map_or_else(TableUpload::default, |bounds| {
                bounds.update(encoder, uploads, writes)
            })
    }
}

impl super::super::instance_buffers::InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn bounds_memory(&self) -> (u64, u64) {
        match self {
            Self::SceneTables(tables) => tables.bounds.as_ref().map_or((0, 0), |table| {
                (table.table.capacity, table.table.values.len() as u64 * 32)
            }),
            _ => (0, 0),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn bounds_buffer(&self) -> Option<&wgpu::Buffer> {
        match self {
            Self::SceneTables(tables) => tables.bounds_buffer(),
            _ => None,
        }
    }

    pub(in crate::canvas_wgpu::scene) fn update_full_bounds(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        bounds: &SceneBounds,
    ) -> TableUpload {
        match self {
            Self::SceneTables(tables) => {
                // 完整快照兼容入口可能只重排来源而保留绘制引用；此时也重建派生映射。
                if let Some(table) = &mut tables.bounds {
                    table.source_slots = bounds
                        .world_records()
                        .map(|(_, id, _)| {
                            tables.identities.keys[&ObjectKey::Object(id.into())].slot
                        })
                        .collect();
                }
                tables.update_bounds(
                    encoder,
                    uploads,
                    bounds
                        .world_records()
                        .map(|(source, _, bound)| (source, bound)),
                )
            }
            _ => TableUpload::default(),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn update_delta_bounds(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        bounds: &SceneBounds,
        changes: &BoundsChanges,
    ) -> TableUpload {
        match self {
            Self::SceneTables(tables) => {
                tables.update_bounds(encoder, uploads, bounds.changed_world_records(changes))
            }
            _ => TableUpload::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finite_large_aabb_does_not_overflow_during_gpu_packing() {
        let m = f32::MAX;
        let packed = ObjectBounds::from(Some(SceneAabb {
            minimum: [m * 0.9, -m, m * 0.8],
            maximum: [m * 0.95, m, m * 0.85],
            occlusion_padding: None,
        }));
        assert!(packed.center.iter().all(|value| value.is_finite()));
        assert!(packed.extent.iter().all(|value| value.is_finite()));
        assert!(packed.center[0] > m * 0.9 && packed.center[0] < m * 0.95);
        assert_eq!(packed.center[1], 0.0);
        assert_eq!(packed.extent[1], m);
        assert!(packed.extent[..3].iter().all(|value| *value > 0.0));
    }
}
