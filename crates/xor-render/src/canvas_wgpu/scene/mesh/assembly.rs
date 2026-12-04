//! 共享几何/实例批次装配入口；循环、几何和LOD载荷按责任分叶。
use super::geometry::{business_tint, object_transform};
use super::{
    PrimitiveMeshes, SceneBatch, SceneInstance, SceneMesh, SceneMeshAssetView, append_mesh,
};
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
use crate::production::{CompiledMaterialLibrary, RenderMeshAsset};
use std::collections::HashMap;
use std::ops::Range;

mod batching;
mod builder;
mod finalize;
mod flatten;
mod geometry_capacity;
mod geometry_family;
mod helpers;
mod inline_graphs;
mod lightmap;
mod lod_sources;
mod native;
mod surface_layers;
mod terrain_bindings;
mod terrain_bounds;
mod terrain_family;
mod wind;
use batching::{BatchGroup, BatchKey, MaterialSignature};
pub(in crate::canvas_wgpu::scene) use builder::build_scene_with_lightmaps;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use helpers::build_scene_with_assets;
use helpers::{append_geometry, geometry_key, resolve_material};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum GeometryKey {
    Cube,
    Sphere,
    Plane,
    Asset(String, u64),
    AnimatedAsset(String, u64, String),
}
#[derive(Debug, Clone)]
struct GeometrySubmesh {
    primitive: crate::production::RenderPrimitiveBinding,
    vertex_base: u32,
    indices: Range<u32>,
    edge_indices: Range<u32>,
    /// 仅当每条边都精确引用平面三角边时，允许使用owner平面深度恢复。
    owner_edge_depth: bool,
    material_slot: usize,
    default_material: Option<String>,
    uv1_available: bool,
    tangent_tex_coord: u32,
    volume_transform: Option<xor_asset::ModelVolumeTransform>,
}
#[derive(Debug, Clone)]
struct GeometrySlice {
    submeshes: Vec<GeometrySubmesh>,
}

/// 旧测试参考保持六参；产品完整计划使用带本次已解析资产的fallible入口。
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn build_scene(
    scene: &CanvasSceneSnapshot,
    gizmo_mode: CanvasGizmoMode,
    primitives: &PrimitiveMeshes,
    meshes: &HashMap<String, RenderMeshAsset>,
    materials: &CompiledMaterialLibrary,
    storage_parameters: bool,
) -> SceneMesh {
    build_scene_with_assets(
        scene,
        gizmo_mode,
        primitives,
        SceneMeshAssetView {
            meshes,
            lods: &HashMap::new(),
            terrains: &HashMap::new(),
            controls: &HashMap::new(),
            max_buffer_size: u64::MAX,
            geometry_page_bytes: 16 * 1024 * 1024,
            geometry_prepare_limit_bytes: u64::MAX,
            lod_enabled: false,
            cancel: None,
            joint_cpu_limit: None,
        },
        materials,
        storage_parameters,
    )
    .expect("测试基线共享几何必须合法")
}

type ParameterKey = (
    [u32; crate::canvas_wgpu::scene::materials::MaterialParameters::WORDS],
    Option<[u8; 32]>,
    super::super::materials::named::BindingKey,
);

fn register_parameters(
    output: &mut SceneMesh,
    slots: &mut HashMap<ParameterKey, u32>,
    material: &crate::production::ResolvedRenderMaterial,
) -> u32 {
    let value = crate::canvas_wgpu::scene::materials::MaterialParameters::from(material);
    // 参数尚未写GPU图ordinal；相同标量但不同图必须保留独立槽。
    let key = (
        value.signature(),
        material.program.as_ref().map(|graph| graph.digest()),
        super::super::materials::named::key(&material.named_parameters),
    );
    *slots.entry(key).or_insert_with(|| {
        let slot = output.material_parameters.len() as u32;
        output.material_parameters.push(value);
        output.material_programs.push(material.program.clone());
        output
            .material_named_bindings
            .push(material.named_parameters.clone());
        slot
    })
}
#[cfg(test)]
mod alpha_tests;
#[cfg(test)]
mod graph_tests;
#[cfg(test)]
mod lod_tests;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) mod native_tests;
#[cfg(test)]
mod tests;
