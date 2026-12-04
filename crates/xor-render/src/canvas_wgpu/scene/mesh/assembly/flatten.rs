//! 保持旧group与边线来源次序；LOD输入与已有实例逐行对齐。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use lod_sources::GroupLodSources;

pub(super) fn flatten_groups(
    output: &mut SceneMesh,
    groups: Vec<BatchGroup>,
    group_lods: Option<Vec<GroupLodSources>>,
    draw_order: usize,
    storage_parameters: bool,
    cold_limit: u64,
) -> Result<(), CanvasRenderError> {
    let mut terrain = crate::canvas_wgpu::scene::terrain::catalog::TerrainCatalogBuilder::default();
    let mut edge_order = Vec::with_capacity(draw_order);
    let mut group_lods = group_lods.map(|groups| groups.into_iter());
    for group in groups {
        let start =
            u32::try_from(output.instances.len()).map_err(|_| geometry_family::overflow())?;
        for (instance, object_id, parameter_slot, order, inline) in group.instances {
            output.register_edge_tone(&instance);
            let slot =
                u32::try_from(output.instances.len()).map_err(|_| geometry_family::overflow())?;
            edge_order.push((order, output.batches.len(), slot));
            output.instances.push(instance);
            output.instance_materials.push(parameter_slot);
            output.inline_parameters.push(inline);
            output.instance_objects.push(Some(object_id));
        }
        let end = u32::try_from(output.instances.len()).map_err(|_| geometry_family::overflow())?;
        let double_sided = group.material.surface.double_sided;
        if let Some(lods) = &mut group_lods {
            lods.next().expect("同一次装配group/LOD配对").append(
                output,
                start..end,
                &mut terrain,
            )?;
        }
        output.batches.push(SceneBatch {
            primitive: group.primitive,
            terrain_patch_bounds: group.terrain_patch_bounds,
            draw_domain: group.draw_domain,
            wind_recipe: group.wind_recipe,
            indices: group.indices,
            edge_indices: group.edge_indices,
            owner_edge_depth: group.owner_edge_depth,
            instances: start..end,
            material_key: crate::canvas_wgpu::scene::materials::MaterialBindingKey::new(
                &group.material,
                storage_parameters,
            )
            .with_normal(group.normal)
            .with_control(group.control)
            .with_derivative_normal(group.derivative_normal)
            .with_coating(group.coated, group.derivative_coat_normal)
            .with_glass(group.glass)
            .with_surface_layers(group.surface_layers, group.sheen)
            .with_lightmap(group.lightmap)
            .with_wind(group.wind_recipe.is_some()),
            material: group.material,
            volume_transform: group.volume_transform,
            casts_shadow: group.casts_shadow && !group.hlod_proxy,
            hlod_proxy: group.hlod_proxy,
            mirrored: group.mirrored,
            double_sided,
            always_shaded: false,
        });
    }
    output.terrain = terrain.finish(cold_limit)?;
    edge_order.sort_unstable_by_key(|(order, _, _)| *order);
    for (_, batch, slot) in edge_order {
        if let Some(last) = output
            .edge_batches
            .last_mut()
            .filter(|last| last.batch == batch && last.instances.end == slot)
        {
            last.instances.end += 1;
        } else {
            output.edge_batches.push(super::super::SceneEdgeBatch {
                batch,
                instances: slot..slot + 1,
            });
        }
    }
    Ok(())
}
