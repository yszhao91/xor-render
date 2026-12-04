//! 图只消费冻结的物理根；逻辑目录位置不变，Copy和别名Read必须落在同一资源上。
use super::super::{GpuTexture, TextureResidencyDescriptor};
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::AllocationIdentity};
use std::{collections::HashMap, hash::Hash, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct TexturePhysicalGraphPlan {
    pub logical_root_slots: Arc<[u32]>,
    pub new_upload_root_slots: Arc<[u32]>,
    /// 同逻辑目录长度；别名重复根的原纹理预算域真实lease.id，新上传尚无allocation。
    pub root_allocation_ids: Arc<[Option<u64>]>,
}
pub(in crate::canvas_wgpu::scene::textures) fn from_owners<K: Eq + Hash + Clone>(
    directory: &[TextureResidencyDescriptor],
    owners: &HashMap<String, (K, bool, Option<u64>)>,
) -> Result<TexturePhysicalGraphPlan, CanvasRenderError> {
    let mut roots = HashMap::new();
    let mut logical = Vec::with_capacity(directory.len());
    let mut uploads = Vec::new();
    let mut allocations = Vec::with_capacity(directory.len());
    for (slot, descriptor) in directory.iter().enumerate() {
        let slot =
            u32::try_from(slot).map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
        let (identity, fresh, allocation) = owners
            .get(&descriptor.key)
            .expect("未来合法目录必须有同次冻结物理owner");
        let root = *roots.entry(identity.clone()).or_insert(slot);
        if root == slot && *fresh {
            uploads.push(root);
        }
        logical.push(root);
        allocations.push(*allocation);
    }
    Ok(TexturePhysicalGraphPlan {
        logical_root_slots: logical.into(),
        new_upload_root_slots: uploads.into(),
        root_allocation_ids: allocations.into(),
    })
}
pub(super) fn current(
    directory: &[TextureResidencyDescriptor],
    textures: &HashMap<String, GpuTexture>,
) -> TexturePhysicalGraphPlan {
    let owners: HashMap<String, (AllocationIdentity, bool, Option<u64>)> = textures
        .iter()
        .map(|(key, texture)| {
            (
                key.clone(),
                (
                    texture.lease.allocation_identity(),
                    false,
                    Some(texture.lease.id()),
                ),
            )
        })
        .collect();
    from_owners(directory, &owners).expect("已准入目录计数与实际owner一致")
}
