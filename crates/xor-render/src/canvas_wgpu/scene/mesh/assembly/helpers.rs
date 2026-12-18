//! 共享几何、材质解析与工具批次的装配辅助。
use super::*;
use crate::canvas_wgpu::scene::gizmo_mesh::append_gizmo;
use crate::canvas_wgpu::scene::mesh::edges::{
    append_builtin_edges, append_explicit_edges, append_unique_edges,
};
use crate::canvas_wgpu::scene::mesh::geometry::{append_imported_mesh, vec3};
use crate::production::{RenderMaterialSurface, ResolvedRenderMaterial};
use rcmg_core::Mat4;
pub(super) mod owner_edges;
pub(super) fn geometry_key(
    shape: CanvasSceneShape,
    imported: Option<&RenderMeshAsset>,
) -> GeometryKey {
    imported.map_or_else(
        || match shape {
            CanvasSceneShape::Cube => GeometryKey::Cube,
            CanvasSceneShape::Sphere => GeometryKey::Sphere,
            CanvasSceneShape::Plane => GeometryKey::Plane,
        },
        |mesh| GeometryKey::Asset(mesh.key.clone(), mesh.revision),
    )
}

pub(super) fn append_geometry(
    output: &mut SceneMesh,
    shape: CanvasSceneShape,
    imported: Option<&RenderMeshAsset>,
    primitives: &PrimitiveMeshes,
) -> GeometrySlice {
    let index_start = output.indices.len() as u32;
    if let Some(mesh) = imported {
        let vertex_base = output.vertices.len() as u32;
        append_imported_mesh(
            &mut output.vertices,
            &mut output.indices,
            mesh,
            Mat4::IDENTITY,
            [1.0; 4],
        );
        let submeshes = mesh
            .submeshes
            .iter()
            .map(|submesh| {
                let indices = index_start + submesh.index_start
                    ..index_start + submesh.index_start + submesh.index_count;
                let owner_edge_depth = owner_edges::has_flat_surface_owner(mesh, submesh);
                GeometrySubmesh {
                    primitive: submesh.primitive,
                    vertex_base: 0,
                    edge_indices: match &submesh.edge_indices {
                        Some(edges) => {
                            append_explicit_edges(&mut output.indices, vertex_base, edges)
                        }
                        None => append_unique_edges(&mut output.indices, indices.clone()),
                    },
                    indices,
                    owner_edge_depth,
                    material_slot: submesh.material_slot as usize,
                    default_material: submesh.default_material.clone(),
                    uv1_available: submesh.uv1_available,
                    tangent_tex_coord: submesh.tangent_tex_coord,
                    volume_transform: submesh.volume_transform,
                }
            })
            .collect();
        return GeometrySlice { submeshes };
    }
    let vertex_base = output.vertices.len() as u32;
    append_mesh(
        &mut output.vertices,
        &mut output.indices,
        primitives.get(shape),
        Mat4::IDENTITY,
        [1.0; 4],
    );
    let indices = index_start..output.indices.len() as u32;
    GeometrySlice {
        submeshes: vec![GeometrySubmesh {
            primitive: Default::default(),
            vertex_base: 0,
            edge_indices: append_builtin_edges(
                &mut output.indices,
                shape,
                vertex_base,
                indices.clone(),
            ),
            indices,
            owner_edge_depth: false,
            material_slot: 0,
            default_material: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: Some(xor_asset::ModelVolumeTransform::identity()),
        }],
    }
}

#[cfg(test)]
#[path = "helpers/builtin_edge_tests.rs"]
mod builtin_edge_tests;

pub(super) fn resolve_material(
    object: &CanvasSceneObject,
    slot: usize,
    mesh_default: Option<&str>,
    library: &CompiledMaterialLibrary,
    inline_graphs: &super::inline_graphs::InlineGraphPrograms,
) -> Result<(ResolvedRenderMaterial, bool), crate::canvas_wgpu::CanvasRenderError> {
    let requested = object.material.selected_key(slot, mesh_default);
    let (mut material, inline) = if let Some(material) = requested.and_then(|key| library.get(key))
    {
        (material.clone(), false)
    } else {
        let mut material = ResolvedRenderMaterial::inline(
            format!("inline:{}:{slot}", object.id),
            object.material.inline_surface.clone(),
        );
        material
            .textures
            .clone_from(&object.material.inline_textures);
        material.program = inline_graphs.get(&object.material.inline_graph);
        (material, true)
    };
    // 对象开关跟随当前槽位副本，不污染其它对象共享的源材质。
    material.thin_diffuse_from_alpha = object.material.thin_diffuse_from_alpha;
    Ok((material, inline))
}

pub(super) fn append_object_gizmo(
    output: &mut SceneMesh,
    object: &CanvasSceneObject,
    gizmo_mode: CanvasGizmoMode,
    primitives: &PrimitiveMeshes,
    parameters: &mut HashMap<super::ParameterKey, u32>,
    storage_parameters: bool,
) {
    // 同一装配的工具模式一致。复用唯一索引区间，每个锚点仅增加实例。
    let index_start = if output.gizmo_instances.is_empty() {
        let start = output.indices.len() as u32;
        append_gizmo(
            &mut output.vertices,
            &mut output.indices,
            vec3([0.0; 3]),
            gizmo_mode,
            primitives,
        );
        start
    } else {
        output
            .batches
            .last()
            .expect("工具批次连续追加")
            .indices
            .start
    };
    let instance_start = output.instances.len() as u32;
    output.instances.push(
        SceneInstance::new(object.gizmo_basis.transform(object.position), [1.0; 4])
            .with_debug_passthrough()
            .with_layers(if object.selected {
                object.layers.bits()
            } else {
                0
            })
            .with_lighting_layers(object.lighting_layers.bits()),
    );
    output.instance_objects.push(None);
    output
        .gizmo_instances
        .push((instance_start, object.id.clone()));
    let material = ResolvedRenderMaterial::inline(
        "__xor_gizmo",
        RenderMaterialSurface {
            unlit: true,
            ..RenderMaterialSurface::default()
        },
    );
    let parameter_slot = register_parameters(output, parameters, &material);
    output.instance_materials.push(parameter_slot);
    output.inline_parameters.push(false);
    output.batches.push(SceneBatch {
        primitive: Default::default(),
        terrain_patch_bounds: None,
        draw_domain: super::super::SceneDrawDomain::EditorOverlay,
        wind_recipe: None,
        indices: index_start..output.indices.len() as u32,
        edge_indices: 0..0,
        owner_edge_depth: false,
        instances: instance_start..output.instances.len() as u32,
        material_key: crate::canvas_wgpu::scene::materials::MaterialBindingKey::new(
            &material,
            storage_parameters,
        ),
        material,
        volume_transform: None,
        casts_shadow: false,
        hlod_proxy: false,
        mirrored: false,
        double_sided: true,
        always_shaded: true,
    });
}

/// 旧无Lightmap装配wrapper保持原数据身份；真实入口借同次已验证receiver目录。
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn build_scene_with_assets(
    scene: &CanvasSceneSnapshot,
    gizmo_mode: CanvasGizmoMode,
    primitives: &PrimitiveMeshes,
    assets: SceneMeshAssetView<'_>,
    materials: &CompiledMaterialLibrary,
    storage_parameters: bool,
) -> Result<SceneMesh, crate::canvas_wgpu::CanvasRenderError> {
    super::builder::build_scene_with_lightmaps::<false>(
        scene,
        gizmo_mode,
        primitives,
        assets,
        materials,
        storage_parameters,
        None,
    )
}

/// 工具几何沿原额度与LOD源装配；从主装配循环移出，不改变顺序或预算。
pub(super) fn append_scene_gizmos(
    output: &mut SceneMesh,
    gizmos: Vec<&CanvasSceneObject>,
    gizmo_mode: CanvasGizmoMode,
    primitives: &PrimitiveMeshes,
    parameters: &mut HashMap<super::ParameterKey, u32>,
    storage_parameters: bool,
    assets: &SceneMeshAssetView<'_>,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    for object in gizmos {
        if output.gizmo_instances.is_empty() {
            geometry_family::check_gizmo(
                output,
                gizmo_mode,
                primitives,
                assets.geometry_prepare_limit_bytes,
            )?;
        }
        append_object_gizmo(
            output,
            object,
            gizmo_mode,
            primitives,
            parameters,
            storage_parameters,
        );
        if assets.lod_enabled {
            lod_sources::append_gizmo_source(output)?;
        }
    }
    Ok(())
}
