//! 所有身份/字段/暂存校验先完成；不修改表、scope、上传池或预算。
use super::{ObjectMetaWrite, ObjectTableDeltaPlan};
use crate::canvas_wgpu::{
    scene::{
        gpu_scene::{
            buffers::{updated_objects, TablePatch},
            GpuSceneTables, ObjectAppearance, ObjectTransform,
        },
        mesh::{SceneInstance, SceneMesh},
    },
    CanvasRenderError,
};

pub(super) fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__gpu_scene".into(),
        reason: "局部对象身份或重复载荷与当前命名域不一致",
    }
}

/// 普通Copy与可选Scatter各有上界；包头、行地址及实际对齐均在提交前计入。
pub(super) fn upload_cost<T>(
    patch: &TablePatch<T>,
    alignment: u64,
) -> Result<(u64, u64), CanvasRenderError> {
    let overflow = super::super::super::instance_buffers::budget::overflow;
    let stride = std::mem::size_of::<T>() as u64;
    let copy = super::super::buffers::checked_range_bytes(&patch.ranges, stride)?;
    if !patch.scatter_candidate() {
        return Ok((copy, 0));
    }
    let packet = u64::try_from(patch.writes.len())
        .ok()
        .and_then(|n| n.checked_mul(stride.checked_add(4)?))
        .and_then(|n| n.checked_add(16))
        .ok_or_else(overflow)?;
    let patch = packet.checked_add(alignment.max(4)).ok_or_else(overflow)?;
    Ok((copy.max(packet.checked_add(8).ok_or_else(overflow)?), patch))
}

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn plan_instance_delta(
        &self,
        mesh: &SceneMesh,
        draws: &[(u32, SceneInstance)],
        metadata: &[ObjectMetaWrite],
        alignment: u64,
    ) -> Result<ObjectTableDeltaPlan, CanvasRenderError> {
        let mut objects = Vec::with_capacity(draws.len());
        let mut owners = std::collections::HashMap::with_capacity(metadata.len());
        for write in metadata {
            let reference = self.identities.keys.get(&write.owner).ok_or_else(invalid)?;
            if let Some(old) = owners.insert(reference.slot, write) {
                if old.owner != write.owner
                    || old.layers != write.layers
                    || old.lighting_layers != write.lighting_layers
                    || old.shadow_flags != write.shadow_flags
                    || old.interaction_flags != write.interaction_flags
                {
                    return Err(invalid());
                }
            }
        }
        for (draw, instance) in draws {
            let reference = self
                .references
                .values
                .get(*draw as usize)
                .ok_or_else(invalid)?;
            let identity = self
                .metadata
                .values
                .get(reference.slot as usize)
                .ok_or_else(invalid)?;
            if identity.alive != 1
                || identity.generation != reference.generation
                || identity.scope != reference.scope
                || reference.scope != self.identities.scope()
            {
                return Err(invalid());
            }
            let owner = owners.get(&reference.slot).ok_or_else(invalid)?;
            let source = mesh
                .instance_objects
                .get(*draw as usize)
                .ok_or_else(invalid)?;
            let owner_matches = match (&owner.owner, source) {
                (super::super::ObjectKey::Object(id), Some(source)) => {
                    id.as_ref() == source.as_str()
                }
                (super::super::ObjectKey::Gizmo(id), None) => mesh
                    .gizmo_instances
                    .binary_search_by_key(draw, |(slot, _)| *slot)
                    .ok()
                    .is_some_and(|index| mesh.gizmo_instances[index].1.as_str() == id.as_ref()),
                _ => false,
            };
            if !owner_matches
                || owner.layers != instance.layers()
                || owner.lighting_layers != instance.lighting_layers()
                || owner.shadow_flags != instance.shadow_flags()
                || owner.interaction_flags != instance.interaction_flags()
            {
                return Err(invalid());
            }
            objects.push((reference.slot as usize, *instance));
        }
        objects.sort_unstable_by_key(|(slot, _)| *slot);
        if objects
            .windows(2)
            .any(|p| p[0].0 == p[1].0 && p[0].1 != p[1].1)
        {
            return Err(invalid());
        }
        objects.dedup_by_key(|(slot, _)| *slot);
        // 各字段仅在实际变化时分配，层-only不为112B载荷预留k条数组。
        let mut transforms = Vec::new();
        let mut appearances = Vec::new();
        for (slot, instance) in objects {
            let transform = ObjectTransform::from(instance);
            let appearance = ObjectAppearance::from(instance);
            if self.transforms.values.get(slot).ok_or_else(invalid)? != &transform {
                transforms.push((slot, transform));
            }
            if self.appearances.values.get(slot).ok_or_else(invalid)? != &appearance {
                appearances.push((slot, appearance));
            }
        }
        let transforms = TablePatch::new(transforms);
        let appearances = TablePatch::new(appearances);
        let metadata = TablePatch::new(super::metadata::plan_metadata(
            &self.identities,
            &self.metadata.values,
            metadata,
        )?);
        let records = updated_objects([&transforms.ranges, &appearances.ranges, &metadata.ranges]);
        let (staging_bytes, scatter_bytes) = [
            upload_cost(&transforms, alignment)?,
            upload_cost(&appearances, alignment)?,
            upload_cost(&metadata, alignment)?,
        ]
        .into_iter()
        .try_fold((0_u64, 0_u64), |(a, b), (copy, patch)| {
            let overflow = super::super::super::instance_buffers::budget::overflow;
            Ok::<_, CanvasRenderError>((
                a.checked_add(copy).ok_or_else(overflow)?,
                b.checked_add(patch).ok_or_else(overflow)?,
            ))
        })?;
        Ok(ObjectTableDeltaPlan {
            transforms,
            appearances,
            metadata,
            records: u32::try_from(records).map_err(|_| invalid())?,
            staging_bytes,
            scatter_bytes,
            scope: self.identities.scope(),
            leases: [
                self.transforms.lease.clone(),
                self.appearances.lease.clone(),
                self.metadata.lease.clone(),
            ],
        })
    }
}
