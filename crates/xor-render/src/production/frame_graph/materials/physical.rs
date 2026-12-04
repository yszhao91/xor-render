//! 同版物理根的唯一图资源；源修订/逻辑名称仍保留在原目录。
use super::MaterialGraphLayout;
use crate::{AccessMode, RenderGraph, ResourceDesc, ResourceId, ResourceType};
use std::collections::HashSet;

impl MaterialGraphLayout {
    pub(in crate::production::frame_graph) fn texture_root_slot(&self, slot: usize) -> usize {
        self.texture_root_slots
            .get(slot)
            .map_or(slot, |root| *root as usize)
    }

    pub(in crate::production::frame_graph) fn texture_root_for_allocation(
        &self,
        allocation_id: u64,
    ) -> Option<usize> {
        self.texture_allocation_ids
            .iter()
            .position(|id| *id == Some(allocation_id))
            .map(|slot| self.texture_root_slot(slot))
    }
}

pub(super) fn valid(layout: &MaterialGraphLayout) -> bool {
    let count = layout.textures.len();
    if layout.texture_root_slots.is_empty() {
        return layout.texture_allocation_ids.is_empty() && layout.texture_upload_roots.is_empty();
    }
    if layout.texture_root_slots.len() != count
        || layout.texture_allocation_ids.len() != count
        || layout.texture_upload_roots.windows(2).any(|v| v[0] >= v[1])
    {
        return false;
    }
    let mut allocation_ids = HashSet::new();
    for (slot, texture) in layout.textures.iter().enumerate() {
        let root = layout.texture_root_slots[slot] as usize;
        if root > slot || layout.texture_root_slots[root] as usize != root {
            return false;
        }
        let physical = &layout.textures[root];
        if texture.extent != physical.extent
            || texture.mip_count != physical.mip_count
            || texture.format != physical.format
            || layout.texture_allocation_ids[slot] != layout.texture_allocation_ids[root]
        {
            return false;
        }
        if root == slot {
            let uploaded = layout
                .texture_upload_roots
                .binary_search(&(root as u32))
                .is_ok();
            match layout.texture_allocation_ids[root] {
                Some(id) if id != 0 && !uploaded && allocation_ids.insert(id) => {}
                None if uploaded => {}
                _ => return false,
            }
        }
    }
    layout.texture_upload_roots.iter().all(|root| {
        let root = *root as usize;
        root < count && layout.texture_root_slots[root] as usize == root
    })
}

pub(super) fn import(
    graph: &mut RenderGraph,
    layout: &MaterialGraphLayout,
) -> (Vec<ResourceId>, Vec<(ResourceId, AccessMode)>) {
    let mut logical = Vec::with_capacity(layout.textures.len());
    let mut writes = Vec::new();
    for (slot, texture) in layout.textures.iter().enumerate() {
        let root = layout.texture_root_slot(slot);
        if root != slot {
            logical.push(logical[root]);
            continue;
        }
        let uploaded = layout
            .texture_upload_roots
            .binary_search(&(root as u32))
            .is_ok();
        let mut name = format!(
            "material_texture_{slot}_{}_r{}_first{}_mips{}_{:?}",
            texture.key,
            texture.source_revision,
            texture.first_source_mip,
            texture.mip_count,
            texture.format
        );
        if let Some(digest) = texture.derived_payload_digest {
            use std::fmt::Write;
            name.push_str("_derived_");
            for byte in digest {
                write!(&mut name, "{byte:02x}").expect("String写入不会失败");
            }
        }
        let id = graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name,
            resource_type: ResourceType::Texture,
            width: Some(texture.extent[0]),
            height: Some(texture.extent[1]),
            size: texture.logical_bytes(),
            // 新根必须由原真实SceneUpload初始化；Ready根保持跨帧持久输入。
            transient: uploaded,
        });
        logical.push(id);
        if uploaded {
            writes.push((id, AccessMode::Write));
        }
    }
    (logical, writes)
}
