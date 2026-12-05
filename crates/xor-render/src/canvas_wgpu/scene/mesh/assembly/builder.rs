//! 单次装配循环：只建立原source行，LOD只扩共享几何和候选目录。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use geometry_family::{GeometryFamilies, GeometryFamily};
use lod_sources::GroupLodSources;

pub(in crate::canvas_wgpu::scene) fn build_scene_with_lightmaps(
    scene: &CanvasSceneSnapshot,
    gizmo_mode: CanvasGizmoMode,
    primitives: &PrimitiveMeshes,
    assets: SceneMeshAssetView<'_>,
    materials: &CompiledMaterialLibrary,
    storage_parameters: bool,
    lightmaps: Option<&crate::canvas_wgpu::scene::materials::lightmap::LightmapReceiverPlan>,
) -> Result<SceneMesh, CanvasRenderError> {
    crate::canvas_wgpu::scene::terrain::validation::scene(scene, assets.terrains)?;
    let mut output = SceneMesh {
        hlod: std::sync::Arc::new(
            crate::canvas_wgpu::scene::hlod::membership::HlodMembership::build(
                scene,
                assets.geometry_prepare_limit_bytes,
            )
            .map_err(crate::canvas_wgpu::scene::hlod::error::map)?,
        ),
        ..SceneMesh::default()
    };
    let mut families =
        GeometryFamilies::new(assets.geometry_page_bytes.min(assets.max_buffer_size));
    let mut coverage_meshes = std::collections::HashSet::new();
    let mut primitives_cache = HashMap::<GeometryKey, GeometryFamily>::new();
    let mut batch_lookup = HashMap::<BatchKey, usize>::new();
    let mut groups = Vec::<BatchGroup>::new();
    let mut group_lods = assets.lod_enabled.then(Vec::<GroupLodSources>::new);
    let mut gizmos = Vec::new();
    let mut parameters = HashMap::new();
    let mut winds = HashMap::new();
    let inline_graphs = super::inline_graphs::InlineGraphPrograms::compile(scene)?;
    let mut draw_order = 0;
    for (scene_index, object) in scene
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.keeps_render_geometry())
    {
        crate::canvas_wgpu::scene::cpu_preparation::checkpoint(assets.cancel)?;
        let imported = object
            .mesh_asset
            .as_deref()
            .and_then(|key| assets.meshes.get(key));
        let key = imported.filter(|m| m.animation.is_some()).map_or_else(
            || geometry_key(object.shape, imported),
            |m| GeometryKey::AnimatedAsset(m.key.clone(), m.revision, object.id.clone()),
        );
        let family = if let Some(mesh) = imported {
            families.get_or_append(
                &mut output,
                mesh,
                assets.lods.get(&mesh.key),
                assets.terrains.get(&mesh.key),
                assets.geometry_prepare_limit_bytes,
                assets.lod_enabled,
                &object.id,
                scene_index,
                assets.cancel,
            )?
        } else {
            match primitives_cache.entry(key.clone()) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => entry.insert(
                    GeometryFamily::primitive(&mut output, object.shape, primitives, &assets)?,
                ),
            }
        };
        let wind_recipe = super::wind::register(&mut output, &mut winds, object)?;
        let wind = wind_recipe.map(|i| output.wind_recipes[i as usize]);
        let lightmap = lightmaps.and_then(|p| p.binding(&object.id)).cloned();
        let instance = SceneInstance::new(object_transform(object), business_tint())
            .with_interaction(object.selected, object.hovered)
            .with_layers(object.layers.bits())
            .with_lighting_layers(object.lighting_layers.bits())
            .with_shadow_flags(object.shadow_caster_policy.metadata_flags(object.visible));
        let draw_domain = super::super::SceneDrawDomain::from(object.interaction_role);
        let feedback = draw_domain == super::super::SceneDrawDomain::VisualFeedback;
        let hlod_proxy = output.hlod.is_proxy(&object.id);
        let mut shadow_caster = false;
        for (submesh_index, submesh) in family.levels[0].submeshes.iter().enumerate() {
            let (material, inline) = resolve_material(
                object,
                submesh.material_slot,
                submesh.default_material.as_deref(),
                materials,
                &inline_graphs,
            )?;
            super::native::validate(
                submesh.primitive,
                object,
                &material,
                imported,
                hlod_proxy,
                lightmap.is_some(),
            )?;
            if material.surface.mask_coverage == xor_asset::MaterialMaskCoverage::AreaHash {
                crate::canvas_wgpu::scene::alpha_coverage::geometry::validate(
                    object,
                    instance.tint[3],
                    storage_parameters,
                    imported,
                    assets.lods.get(imported.map_or("", |m| m.key.as_str())),
                    &mut coverage_meshes,
                )?;
            }
            super::surface_layers::validate_material(&material, &object.id)?;
            super::surface_layers::validate_anisotropy(
                &material,
                imported,
                assets.lods.get(imported.map_or("", |m| m.key.as_str())),
                submesh_index,
                &object.id,
            )?;
            let needs_uv1 = super::inline_graphs::requires_uv1(&material);
            let normal_coord = material.textures.coordinates.resolved()[1].tex_coord;
            let derivative_normal = family
                .levels
                .iter()
                .any(|level| level.submeshes[submesh_index].tangent_tex_coord != normal_coord);
            let coat_coord = material
                .textures
                .clearcoat
                .as_ref()
                .map_or(0, |c| c.coordinates.resolved()[2].tex_coord);
            let derivative_coat_normal = family
                .levels
                .iter()
                .any(|level| level.submeshes[submesh_index].tangent_tex_coord != coat_coord);
            let coated = material.surface.clearcoat.is_some_and(|c| c.factor > 0.0);
            let sheen = material.surface.sheen.is_some() || material.textures.sheen.is_some();
            let surface_layers = sheen
                || material.surface.anisotropy.is_some()
                || material.textures.anisotropy.is_some();
            super::surface_layers::validate_uv1(needs_uv1, family, submesh_index, &object.id)?;
            let glass = crate::canvas_wgpu::scene::glass::potentially_transmitting(
                &material.surface,
                &material.textures,
            );
            if object.wind.as_ref().is_some_and(|w| w.enabled)
                && material.surface.volume.is_some_and(|v| v.thickness > 0.)
            {
                return Err(super::super::super::wind::invalid(
                    "风变形不支持正厚度体积；薄片保留原语义",
                ));
            }
            if glass && material.surface.volume.is_some_and(|v| v.thickness > 0.) {
                for level in &family.levels {
                    crate::canvas_wgpu::scene::glass::GlassDraw::prepare(
                        level.submeshes[submesh_index].volume_transform,
                        instance.model,
                        true,
                    )
                    .map_err(|reason| {
                        CanvasRenderError::InvalidSceneInstance {
                            object_id: object.id.clone(),
                            reason,
                        }
                    })?;
                }
            }
            let lightmap = lightmap.as_ref().filter(|_| {
                crate::canvas_wgpu::scene::materials::lightmap::diffuse::receives_diffuse(&material)
            });
            let parameter_slot =
                super::lightmap::register(&mut output, &mut parameters, &material, lightmap);
            let lightmap_resource = lightmap.map(|value| value.resource_key(storage_parameters));
            shadow_caster |= !feedback
                && submesh.primitive.is_surface()
                && object.cast_shadows
                && material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend;
            let (normal, control) = super::terrain_bindings::keys(
                scene,
                scene_index,
                object,
                imported,
                &assets,
                &material,
            )?;
            let owner_edge_depth = family.levels.iter().all(|level| {
                level
                    .submeshes
                    .get(submesh_index)
                    .is_some_and(|source| source.owner_edge_depth)
            });
            let batch_key = BatchKey {
                draw_domain,
                primitive: submesh.primitive,
                normal,
                control,
                geometry: key.clone(),
                wind: wind.map(|w| w.key),
                submesh: submesh_index,
                material: MaterialSignature::for_entry(&material, storage_parameters),
                lightmap: lightmap_resource.clone(),
                casts_shadow: submesh.primitive.is_surface() && object.cast_shadows && !feedback,
                hlod_proxy,
                mirrored: instance.mirrored(),
                owner_edge_depth,
            };
            let group_index = if let Some(&index) = batch_lookup.get(&batch_key) {
                index
            } else {
                let index = groups.len();
                let normal = batch_key.normal.clone();
                let control = batch_key.control.clone();
                batch_lookup.insert(batch_key, index);
                if let Some(lods) = &mut group_lods {
                    lods.push(GroupLodSources::new(family, submesh_index));
                }
                groups.push(BatchGroup {
                    draw_domain,
                    primitive: submesh.primitive,
                    terrain_patch_bounds: super::terrain_bounds::for_submesh(
                        &assets,
                        imported,
                        submesh_index,
                        wind_recipe.is_some(),
                        &object.id,
                    )?,
                    normal,
                    control,
                    wind_recipe,
                    indices: submesh.indices.clone(),
                    edge_indices: submesh.edge_indices.clone(),
                    material: material.clone(),
                    derivative_normal,
                    derivative_coat_normal,
                    coated,
                    glass,
                    surface_layers,
                    sheen,
                    lightmap: lightmap_resource,
                    volume_transform: submesh.volume_transform,
                    casts_shadow: submesh.primitive.is_surface()
                        && object.cast_shadows
                        && !feedback,
                    hlod_proxy,
                    mirrored: instance.mirrored(),
                    owner_edge_depth,
                    instances: Vec::new(),
                });
                index
            };
            groups[group_index].coated |= coated;
            groups[group_index].glass |= glass;
            groups[group_index].surface_layers |= surface_layers;
            groups[group_index].sheen |= sheen;
            if let Some(lods) = &mut group_lods {
                lods[group_index].push(family, submesh_index, &material, &object.id, wind)?;
            }
            groups[group_index].instances.push((
                instance,
                object.id.clone(),
                parameter_slot,
                draw_order,
                inline,
            ));
            draw_order += 1;
        }
        output.visible_objects += u32::from(object.visible);
        output.shadow_caster_opt_in_count += usize::from(object.shadow_caster_policy.is_opt_in());
        output.shadow_casters += u32::from(shadow_caster);
        if !feedback && object.visible && object.selected && gizmo_mode != CanvasGizmoMode::Hidden {
            gizmos.push(object);
        }
    }
    flatten::flatten_groups(
        &mut output,
        groups,
        group_lods,
        draw_order,
        storage_parameters,
        assets.geometry_prepare_limit_bytes,
    )?;
    super::helpers::append_scene_gizmos(
        &mut output,
        gizmos,
        gizmo_mode,
        primitives,
        &mut parameters,
        storage_parameters,
        &assets,
    )?;
    super::finalize::finish(&mut output, scene, assets)?;
    Ok(output)
}
