//! 稀疏材质计划只访问变化绘制项和相关参数行，不克隆全部参数/空闲槽位/身份表。

use super::super::materials::MaterialParameters;
use super::super::resources::buffers::{BufferUploadPlan, plan_buffer_upload};
use super::{GpuSceneTables, ObjectRef};
use crate::canvas_wgpu::CanvasRenderError;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::collections::{HashMap, HashSet};

pub(in crate::canvas_wgpu::scene) struct MaterialDeltaPlan {
    pub(super) writes: Vec<(usize, MaterialParameters)>,
    pub(super) references: Vec<(usize, ObjectRef)>,
    pub(super) removed: Vec<(
        [u32; std::mem::size_of::<MaterialParameters>() / std::mem::size_of::<u32>()],
        u32,
    )>,
    pub(super) inserted: Vec<(
        [u32; std::mem::size_of::<MaterialParameters>() / std::mem::size_of::<u32>()],
        u32,
    )>,
    pub(super) counts: Vec<(usize, u32)>,
    pub(super) free_consumed: usize,
    pub(super) freed: Vec<u32>,
    pub(super) len: usize,
    pub(super) upload: BufferUploadPlan,
}

/// 参数COW的目标容量在纯计划阶段获准，提交只消费与实际Buffer一一对应的凭证。
pub(in crate::canvas_wgpu::scene) struct BudgetedMaterialDeltaPlan {
    pub(super) plan: MaterialDeltaPlan,
    pub(super) replacement: Option<ResourceLease>,
}

struct NewValue {
    value: MaterialParameters,
    draws: Vec<(usize, u32)>,
}

impl MaterialDeltaPlan {
    /// COW 扩容与保留旧大容量均直接消费同一 upload 计划，不复制材料表。
    pub(in crate::canvas_wgpu::scene) fn planned_capacity(&self, current: u64) -> u64 {
        self.upload.new_capacity.unwrap_or(current)
    }
}

impl BudgetedMaterialDeltaPlan {
    pub(in crate::canvas_wgpu::scene) fn planned_capacity(&self, current: u64) -> u64 {
        self.plan.planned_capacity(current)
    }
}

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn plan_material_delta(
        &self,
        device: &wgpu::Device,
        writes: &[(u32, MaterialParameters)],
    ) -> Result<BudgetedMaterialDeltaPlan, CanvasRenderError> {
        let mut counts = HashMap::<u32, i64>::new();
        let mut new_lookup = HashMap::new();
        let mut new_values = Vec::<NewValue>::new();
        let mut references = Vec::with_capacity(writes.len());
        for (draw, value) in writes {
            value
                .validate()
                .map_err(|reason| CanvasRenderError::InvalidSceneMaterial { reason })?;
            let draw = *draw as usize;
            let old = self.references.values[draw];
            let signature = value.signature();
            if self.materials.values[old.material_slot as usize].signature() == signature {
                continue;
            }
            *counts.entry(old.material_slot).or_default() -= 1;
            if let Some(slot) = self.material_slots.keys.get(&signature) {
                *counts.entry(*slot).or_default() += 1;
                references.push((
                    draw,
                    ObjectRef {
                        material_slot: *slot,
                        ..old
                    },
                ));
            } else {
                let index = *new_lookup.entry(signature).or_insert_with(|| {
                    let index = new_values.len();
                    new_values.push(NewValue {
                        value: *value,
                        draws: Vec::new(),
                    });
                    index
                });
                new_values[index].draws.push((draw, old.material_slot));
            }
        }
        // 同一事务先汇总引用，交换已有参数、共享拆分/合并都不能误回收仍存活的行。
        let mut released = counts
            .iter()
            .filter_map(|(slot, delta)| {
                (i64::from(self.material_slots.counts[*slot as usize]) + delta == 0)
                    .then_some(*slot)
            })
            .collect::<Vec<_>>();
        released.sort_unstable();
        let released_set: HashSet<_> = released.iter().copied().collect();
        let removed = released
            .iter()
            .map(|slot| (self.materials.values[*slot as usize].signature(), *slot))
            .collect();
        let mut reused = HashSet::new();
        let mut free_consumed = 0;
        let mut len = self.materials.values.len();
        let mut parameter_writes = Vec::with_capacity(new_values.len());
        let mut inserted = Vec::with_capacity(new_values.len());
        let mut release_cursor = 0;
        for value in new_values {
            let own = value
                .draws
                .iter()
                .map(|(_, slot)| *slot)
                .find(|slot| released_set.contains(slot) && !reused.contains(slot));
            // 优先沿用该对象已释放的旧行，低复用场景只改参数，无须重写绘制引用。
            while release_cursor < released.len() && reused.contains(&released[release_cursor]) {
                release_cursor += 1;
            }
            let slot = if let Some(slot) = own {
                reused.insert(slot);
                slot
            } else if let Some(slot) = released.get(release_cursor) {
                reused.insert(*slot);
                release_cursor += 1;
                *slot
            } else if free_consumed < self.material_slots.free.len() {
                free_consumed += 1;
                self.material_slots.free[self.material_slots.free.len() - free_consumed]
            } else {
                let slot =
                    u32::try_from(len).map_err(|_| CanvasRenderError::InvalidSceneMaterial {
                        reason: "材质参数槽位超过 u32 索引空间",
                    })?;
                len += 1;
                slot
            };
            *counts.entry(slot).or_default() += value.draws.len() as i64;
            parameter_writes.push((slot as usize, value.value));
            inserted.push((value.value.signature(), slot));
            for (draw, old_slot) in value.draws {
                if old_slot != slot {
                    references.push((
                        draw,
                        ObjectRef {
                            material_slot: slot,
                            ..self.references.values[draw]
                        },
                    ));
                }
            }
        }
        let counts = counts
            .into_iter()
            .map(|(slot, delta)| {
                let previous = self
                    .material_slots
                    .counts
                    .get(slot as usize)
                    .copied()
                    .unwrap_or(0);
                (
                    slot as usize,
                    u32::try_from(i64::from(previous) + delta).expect("引用汇总不下溢/溢出"),
                )
            })
            .collect();
        let limit = super::buffers::storage_limit(&device.limits());
        let upload = plan_buffer_upload(
            "材质参数表",
            len * (crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE as usize),
            self.materials.capacity,
            limit,
        )?;
        parameter_writes.sort_unstable_by_key(|(slot, _)| *slot);
        references.sort_unstable_by_key(|(draw, _)| *draw);
        let plan = MaterialDeltaPlan {
            writes: parameter_writes,
            references,
            removed,
            inserted,
            counts,
            free_consumed,
            freed: released
                .into_iter()
                .filter(|slot| !reused.contains(slot))
                .collect(),
            len,
            upload,
        };
        let (mut leases, _) = super::super::instance_buffers::budget::reserve_parts(
            &self.budget,
            [None, None, None, None, plan.upload.new_capacity, None],
            None,
        )?;
        Ok(BudgetedMaterialDeltaPlan {
            plan,
            replacement: leases[4].take(),
        })
    }
}
