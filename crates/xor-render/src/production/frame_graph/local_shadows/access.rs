//! 在真实Skin写后、HDR读前插入局部影；全部新票据精确，原对象表仍是GRA02语义读。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionGraphError, ProductionPass as P};
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType as T};
use std::collections::{HashMap, HashSet};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, P)>,
    layout: &LocalShadowGraphLayout,
    materials: &fg::MaterialGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, P)>), ProductionGraphError> {
    if !layout.enabled() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = HashMap::new();
    let mut descriptors = old.resources().cloned().collect::<Vec<_>>();
    descriptors.sort_by_key(|r| r.id.0);
    for r in descriptors {
        ids.insert(r.id, graph.create_resource(r));
    }
    let depth = layout.depth.unwrap();
    let depth_id = graph.create_resource(ResourceDesc {
        id: ResourceId(0),
        name: format!(
            "local_shadow_depth_array_allocation_{}_faces{}",
            depth.allocation_id, depth.layers
        ),
        resource_type: T::Texture,
        width: Some(depth.resolution),
        height: Some(depth.resolution),
        size: Some(depth.logical_bytes),
        transient: true,
    });
    let buffer = |g: &mut RenderGraph, name: &str, b: LocalShadowGraphBuffer| {
        g.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!("local_shadow_{name}_Target_allocation_{}", b.allocation_id),
            resource_type: T::Buffer,
            width: None,
            height: None,
            size: Some(b.logical_bytes),
            transient: false,
        })
    };
    let lookup = buffer(&mut graph, "lookup3344", layout.lookup.unwrap());
    let raster = buffer(&mut graph, "raster80", layout.raster.unwrap());
    let mut shadow = Vec::new();
    let mut select = Vec::new();
    // 与原ShadowMap相同的几何页身份，包括由E79替换的实际current VB。
    for r in old.resources().filter(|r| {
        r.name.starts_with("scene_geometry_page_") || r.name.starts_with("skin_geometry_vertices_")
    }) {
        shadow.push((ids[&r.id], A::Read));
    }
    let mut mask_names = HashSet::new();
    for key in materials.mask_sources.iter() {
        let name = key.as_ref().map_or_else(
            || "material_fallback_white_srgb_Rgba8UnormSrgb_mips1".to_owned(),
            |key| {
                materials
                    .textures
                    .binary_search_by(|t| t.key.cmp(key))
                    .map_or_else(
                        |_| "material_fallback_missing_Rgba8UnormSrgb_mips1".to_owned(),
                        |slot| format!("material_texture_{}_", materials.texture_root_slot(slot)),
                    )
            },
        );
        mask_names.insert(name);
    }
    for r in old.resources().filter(|r| {
        mask_names.iter().any(|name| r.name.starts_with(name))
            || (!mask_names.is_empty() && r.name.starts_with("material_sampling288_"))
    }) {
        shadow.push((ids[&r.id], A::Read));
    }
    // 已有完整scene-table range目录尚OPEN；明确复用同语义，不假造future allocation。
    for name in [
        "world_object_bounds",
        "draw_object_refs",
        "object_identity_meta",
        "surface_scene_instance_transforms",
        "surface_scene_instance_appearances",
        "surface_material_parameters",
    ] {
        let id = old.resources().find(|r| r.name == name).map_or_else(
            || fg::resources::resource(&mut graph, name, T::Buffer, false),
            |r| ids[&r.id],
        );
        shadow.push((id, A::Read));
        if matches!(
            name,
            "world_object_bounds" | "draw_object_refs" | "object_identity_meta"
        ) {
            select.push((id, A::Read));
        }
    }
    shadow.push((raster, A::Read));
    let mut outputs = Vec::new();
    use fg::ShadowCasterGraphRole as R;
    for b in &layout.caster_buffers {
        let writable = matches!(b.role, R::Scratch | R::Visible | R::Indirect);
        let id = graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!(
                "local_shadow_caster_{:?}_Visibility_allocation_{}",
                b.role, b.allocation_id
            ),
            resource_type: T::Buffer,
            width: None,
            height: None,
            size: Some(b.logical_bytes),
            transient: writable,
        });
        if writable {
            outputs.push((id, A::Write));
        } else {
            select.push((id, A::Read));
        }
        if matches!(b.role, R::Visible | R::Indirect | R::Bases) {
            shadow.push((id, A::Read));
        }
    }
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let remap =
        |pairs: &[(ResourceId, A)]| pairs.iter().map(|(r, a)| (ids[r], *a)).collect::<Vec<_>>();
    let mut out = vec![];
    let mut inserted = false;
    for p in passes {
        let kind = mapped
            .iter()
            .find_map(|(id, k)| (*id == p.id).then_some(*k))
            .ok_or(ProductionGraphError::UnknownPass(p.id))?;
        let mut inputs = remap(&p.inputs);
        if kind == P::HdrForward {
            if !outputs.is_empty() {
                fg::assembly::add_pass(
                    &mut graph,
                    &mut out,
                    P::LocalShadowCasterSelection,
                    select.clone(),
                    outputs.clone(),
                );
            }
            fg::assembly::add_pass(
                &mut graph,
                &mut out,
                P::LocalShadowMap,
                shadow.clone(),
                vec![(depth_id, A::Write)],
            );
            inserted = true;
        }
        if matches!(
            kind,
            P::HdrForward | P::GlassForward | P::HdrCoverageTransparent
        ) {
            inputs.extend([(depth_id, A::Read), (lookup, A::Read)]);
        }
        fg::assembly::add_pass(&mut graph, &mut out, kind, inputs, remap(&p.outputs));
    }
    if !inserted {
        return Err(ProductionGraphError::InvalidGraph(
            "局部阴影缺少真实HDR消费者".into(),
        ));
    }
    Ok((graph, out))
}
