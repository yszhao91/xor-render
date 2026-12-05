//! 装配只解析同future目录的地形法线与控制身份，控制源不改变高度几何身份。
use super::{CanvasSceneObject, CanvasSceneSnapshot, RenderMeshAsset, SceneMeshAssetView};
use crate::{
    canvas_wgpu::{
        scene::{
            materials::terrain_normals,
            terrain::{control, surface_normals::NormalBindingKey},
        },
        CanvasRenderError,
    },
    production::ResolvedRenderMaterial,
};
pub(super) fn keys(
    scene: &CanvasSceneSnapshot,
    index: usize,
    object: &CanvasSceneObject,
    mesh: Option<&RenderMeshAsset>,
    assets: &SceneMeshAssetView<'_>,
    material: &ResolvedRenderMaterial,
) -> Result<(Option<NormalBindingKey>, Option<control::ControlSourceKey>), CanvasRenderError> {
    let pair = object
        .mesh_asset
        .as_ref()
        .and_then(|key| assets.terrains.get(key));
    let normal = terrain_normals::binding_key(index, object, mesh, pair, material)?;
    let binding = scene
        .terrain_bindings
        .iter()
        .find(|b| b.object_id == object.id);
    let control = control::binding_key(
        object,
        binding.and_then(|b| b.control_map.as_deref()),
        assets.controls,
        normal.is_some(),
        material,
    )?;
    Ok((normal, control))
}
