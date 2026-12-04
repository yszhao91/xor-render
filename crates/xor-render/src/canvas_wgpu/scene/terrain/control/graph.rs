//! 控制Copy与Main/AOV读共用原MaterialTexture图资源，当前真lease与未来Write严格分开。
use super::{ControlSourceKey, ControlTextureOwner};
use crate::{
    canvas_wgpu::scene::textures::TexturePhysicalGraphPlan,
    production::{MaterialGraphLayout, MaterialGraphTexture, MaterialGraphTextureFormat},
};
use std::sync::Arc;
const PREFIX: &str = "__xor_terrain_control:";
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct ControlGraphEntry {
    pub texture: MaterialGraphTexture,
    allocation: Option<u64>,
}
impl ControlGraphEntry {
    pub(in crate::canvas_wgpu::scene) fn planned(key: &ControlSourceKey) -> Self {
        Self {
            texture: MaterialGraphTexture {
                key: format!("{PREFIX}{}", key.asset_key),
                source_revision: key.revision,
                first_source_mip: 0,
                extent: key.dimensions,
                mip_count: 1,
                format: MaterialGraphTextureFormat::Rgba8Unorm,
                derived_payload_digest: None,
            },
            allocation: None,
        }
    }
    pub(in crate::canvas_wgpu::scene) fn ready(owner: &ControlTextureOwner) -> Self {
        // 图描述来自实际同一Texture，不按作者名猜allocation或尺寸。
        assert_eq!(owner.texture.format(), wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(
            [owner.texture.width(), owner.texture.height()],
            owner.key.dimensions
        );
        assert_eq!(owner.texture.mip_level_count(), 1);
        Self {
            allocation: Some(owner.lease.id()),
            ..Self::planned(&owner.key)
        }
    }
}
/// 只在冷目录变更时合并和重映射；根与所有读别名仍落同一ResourceId。
pub(in crate::canvas_wgpu) fn combine(
    layout: Arc<MaterialGraphLayout>,
    controls: &[ControlGraphEntry],
) -> Arc<MaterialGraphLayout> {
    if controls.is_empty() && !layout.textures.iter().any(|t| t.key.starts_with(PREFIX)) {
        return layout;
    }
    let mut entries = layout
        .textures
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.key.starts_with(PREFIX))
        .map(|(i, t)| (t.clone(), Some(i)))
        .collect::<Vec<_>>();
    entries.extend(controls.iter().map(|e| (e.texture.clone(), None)));
    entries.sort_unstable_by(|a, b| a.0.key.cmp(&b.0.key));
    let mut remap = vec![None; layout.textures.len()];
    for (slot, (_, old)) in entries.iter().enumerate() {
        if let Some(old) = old {
            remap[*old] = Some(slot as u32);
        }
    }
    let mut roots = Vec::with_capacity(entries.len());
    let mut ids = Vec::with_capacity(entries.len());
    let mut uploads = Vec::new();
    for (slot, (texture, old)) in entries.iter().enumerate() {
        if let Some(old) = old {
            let root = layout
                .texture_root_slots
                .get(*old)
                .copied()
                .unwrap_or(*old as u32);
            roots.push(remap[root as usize].expect("原材质物理根不属于Control独立域"));
            ids.push(layout.texture_allocation_ids.get(*old).copied().flatten());
            if layout.texture_upload_roots.contains(&(*old as u32)) {
                uploads.push(slot as u32);
            }
        } else {
            let entry = controls
                .iter()
                .find(|e| e.texture.key == texture.key)
                .expect("冻结控制目录");
            roots.push(slot as u32);
            ids.push(entry.allocation);
            if entry.allocation.is_none() {
                uploads.push(slot as u32);
            }
        }
    }
    Arc::new(MaterialGraphLayout {
        textures: entries
            .into_iter()
            .map(|(t, _)| t)
            .collect::<Vec<_>>()
            .into(),
        texture_root_slots: roots.into(),
        texture_allocation_ids: ids.into(),
        texture_upload_roots: uploads.into(),
        ..(*layout).clone()
    })
}
/// 已提交控制Owner的派生目录，原TextureCache仍唯一拥有普通材质纹理。
pub(in crate::canvas_wgpu::scene) fn current(
    textures: &Arc<[MaterialGraphTexture]>,
    physical: &TexturePhysicalGraphPlan,
    controls: &[ControlGraphEntry],
) -> (Arc<[MaterialGraphTexture]>, TexturePhysicalGraphPlan) {
    if controls.is_empty() {
        return (textures.clone(), physical.clone());
    }
    let layout = combine(
        Arc::new(MaterialGraphLayout {
            textures: textures.clone(),
            texture_root_slots: physical.logical_root_slots.clone(),
            texture_allocation_ids: physical.root_allocation_ids.clone(),
            texture_upload_roots: physical.new_upload_root_slots.clone(),
            ..Default::default()
        }),
        controls,
    );
    (
        layout.textures.clone(),
        TexturePhysicalGraphPlan {
            logical_root_slots: layout.texture_root_slots.clone(),
            root_allocation_ids: layout.texture_allocation_ids.clone(),
            new_upload_root_slots: layout.texture_upload_roots.clone(),
        },
    )
}
