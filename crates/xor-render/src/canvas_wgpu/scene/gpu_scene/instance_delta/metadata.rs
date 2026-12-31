//! 同一对象身份下仅更新整数元数据，保留覆盖种子，拒绝未知位、失效身份或冲突重复写。
use super::super::{ObjectMeta, ObjectSlots};
use super::{plan::invalid, ObjectMetaWrite};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn plan_metadata(
    identities: &ObjectSlots,
    current: &[ObjectMeta],
    metadata: &[ObjectMetaWrite],
) -> Result<Vec<(usize, ObjectMeta)>, CanvasRenderError> {
    let mut meta = Vec::new();
    for write in metadata {
        let reference = identities.keys.get(&write.owner).ok_or_else(invalid)?;
        let slot = reference.slot as usize;
        let old = *current.get(slot).ok_or_else(invalid)?;
        if old.alive != 1
            || old.generation != reference.generation
            || old.scope != reference.scope
            || old.scope != identities.scope()
            || write.interaction_flags & !7 != 0
            || (write.interaction_flags & 4 != 0
                && !matches!(&write.owner, super::super::ObjectKey::Gizmo(_)))
            || write.shadow_flags & !7 != 0
            || (write.shadow_flags & 4 != 0 && write.shadow_flags & 2 == 0)
        {
            return Err(invalid());
        }
        let mut value = old;
        value.reserved = write.interaction_flags;
        value.layer_data = [
            write.layers,
            write.lighting_layers,
            write.shadow_flags,
            old.layer_data[3],
        ];
        meta.push((slot, value));
    }
    meta.sort_unstable_by_key(|(slot, _)| *slot);
    if meta
        .windows(2)
        .any(|p| p[0].0 == p[1].0 && p[0].1 != p[1].1)
    {
        return Err(invalid());
    }
    meta.dedup_by_key(|(slot, _)| *slot);
    meta.retain(|(slot, value)| current[*slot] != *value);
    Ok(meta)
}
