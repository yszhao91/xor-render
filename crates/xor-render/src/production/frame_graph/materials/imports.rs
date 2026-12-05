//! HDR保守读取整份材质目录；Shadow只接真实Mask基色及共享采样参数，不误接M1。
use super::MaterialGraphLayout;
use crate::{AccessMode, RenderGraph, ResourceDesc, ResourceId, ResourceType};

pub(in crate::production::frame_graph) struct MaterialGraphInputs {
    pub(in crate::production::frame_graph) uploads: Vec<(ResourceId, AccessMode)>,
    pub(in crate::production::frame_graph) hdr: Vec<(ResourceId, AccessMode)>,
    pub(in crate::production::frame_graph) shadow_mask: Vec<(ResourceId, AccessMode)>,
}

pub(in crate::production::frame_graph) fn import(
    graph: &mut RenderGraph,
    layout: &MaterialGraphLayout,
) -> MaterialGraphInputs {
    let (textures, mut uploads) = super::physical::import(graph, layout);
    let fallback = layout.fallback_bank.then(|| {
        // 与TextureCache::new_admitted同一四实际descriptor：三1×1和8×8 checker，单mip。
        [
            ("white_srgb_Rgba8UnormSrgb", 1, 4),
            ("white_linear_Rgba8Unorm", 1, 4),
            ("flat_normal_Rgba8Unorm", 1, 4),
            ("missing_Rgba8UnormSrgb", 8, 256),
        ]
        .map(|(name, extent, bytes)| {
            graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("material_fallback_{name}_mips1"),
                resource_type: ResourceType::Texture,
                width: Some(extent),
                height: Some(extent),
                size: Some(bytes),
                transient: false,
            })
        })
    });
    let sampling = layout
        .sampling
        .iter()
        .enumerate()
        .map(|(slot, _)| {
            graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("material_sampling288_{slot}"),
                resource_type: ResourceType::Buffer,
                width: None,
                height: None,
                size: Some(288),
                transient: false,
            })
        })
        .collect::<Vec<_>>();
    let coating = layout
        .coating_sampling
        .iter()
        .enumerate()
        .map(|(slot, _)| {
            graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("material_coating176_{slot}"),
                resource_type: ResourceType::Buffer,
                width: None,
                height: None,
                size: Some(176),
                transient: false,
            })
        })
        .collect::<Vec<_>>();
    let specular = layout
        .specular_sampling
        .iter()
        .enumerate()
        .map(|(slot, _)| {
            graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("material_specular128_{slot}"),
                resource_type: ResourceType::Buffer,
                width: None,
                height: None,
                size: Some(128),
                transient: false,
            })
        });
    let specular = specular.collect::<Vec<_>>();
    let layers = layout.surface_sampling.iter().map(|v| {
        graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: format!(
                "material_surface176_scene_table_allocation_{}",
                v.allocation_id
            ),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(v.logical_bytes),
            transient: false,
        })
    });
    let layers = layers.collect::<Vec<_>>();
    let mut hdr_seen = std::collections::HashSet::new();
    let mut hdr = textures
        .iter()
        .copied()
        .filter(|id| hdr_seen.insert(*id))
        .map(|id| (id, AccessMode::Read))
        .collect::<Vec<_>>();
    if let Some(bank) = fallback {
        hdr.extend(bank.into_iter().map(|id| (id, AccessMode::Read)));
    }
    hdr.extend(super::statistics_import::import(graph, layout));
    hdr.extend(sampling.iter().copied().map(|id| (id, AccessMode::Read)));
    hdr.extend(specular.into_iter().map(|id| (id, AccessMode::Read)));
    hdr.extend(coating.into_iter().map(|id| (id, AccessMode::Read)));
    hdr.extend(layers.into_iter().map(|id| (id, AccessMode::Read)));

    let mut named_seen = std::collections::BTreeMap::new();
    if let Some((allocation, bytes, uploaded)) = layout.named_parameters {
        let resource = graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: format!("material_named_scene_table_allocation_{allocation}"),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(bytes),
            transient: false,
        });
        named_seen.insert(allocation, (resource, uploaded));
        hdr.push((resource, AccessMode::Read));
        if uploaded {
            uploads.push((resource, AccessMode::Write));
        }
    }
    for &(allocation, bytes) in layout.named_parameter_replay.iter() {
        if let Some(&(resource, uploaded)) = named_seen.get(&allocation) {
            if !uploaded {
                uploads.push((resource, AccessMode::Write));
            }
            continue;
        }
        let resource = graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: format!("material_named_scene_table_allocation_{allocation}"),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(bytes),
            transient: false,
        });
        uploads.push((resource, AccessMode::Write));
        named_seen.insert(allocation, (resource, true));
    }
    let mut shadow_mask = Vec::new();
    let mut shadow_seen = std::collections::HashSet::new();
    for key in layout.mask_sources.iter() {
        let bank = fallback.expect("Mask目录必须带已获准实际fallback bank");
        let id = key.as_ref().map_or(bank[0], |key| {
            layout
                .textures
                .binary_search_by(|texture| texture.key.cmp(key))
                .map_or(bank[3], |slot| textures[slot])
        });
        if shadow_seen.insert(id) {
            shadow_mask.push((id, AccessMode::Read));
        }
    }
    if !shadow_mask.is_empty() {
        // 多材质可共享同值288B owner；此处保守读全采样目录，不宣称逐绑定精确子集。
        shadow_mask.extend(sampling.into_iter().map(|id| (id, AccessMode::Read)));
    }
    MaterialGraphInputs {
        uploads,
        hdr,
        shadow_mask,
    }
}
