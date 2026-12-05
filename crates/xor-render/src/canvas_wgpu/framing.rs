//! 场景及子元素共用的真实空间范围计算，不包含 CAD 领域规则。

use super::{object_transform, transform_point, OrbitCamera};
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneSnapshot};
use crate::production::RenderAssetSnapshot;
use rcmg_game::Vec3;
mod mesh_bounds;
use mesh_bounds::MeshBounds;

pub(super) fn focus(
    camera: &mut OrbitCamera,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    ids: Option<&[String]>,
) -> bool {
    focus_with_mask(
        camera,
        scene,
        assets,
        ids,
        scene
            .camera
            .map_or(crate::canvas_scene::CanvasLayerMask::ALL, |camera| {
                camera.cull_mask
            }),
    )
}

pub(super) fn focus_with_mask(
    camera: &mut OrbitCamera,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    ids: Option<&[String]>,
    mask: crate::canvas_scene::CanvasLayerMask,
) -> bool {
    let Some((center, radius)) = focus_bounds(scene, assets, ids, mask) else {
        return false;
    };
    camera.focus(center, radius)
}

/// 专业显式view按实际长宽比/视场拟合；legacy入口仍保原合同。
pub(super) fn focus_with_mask_fitted(
    camera: &mut OrbitCamera,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    ids: Option<&[String]>,
    mask: crate::canvas_scene::CanvasLayerMask,
    aspect: f32,
) -> bool {
    let Some((center, radius)) = focus_bounds(scene, assets, ids, mask) else {
        return false;
    };
    camera.focus_fitted(center, radius, aspect)
}
fn focus_bounds(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    ids: Option<&[String]>,
    mask: crate::canvas_scene::CanvasLayerMask,
) -> Option<(Vec3, f32)> {
    let mut minimum = Vec3::splat(f32::INFINITY);
    let mut maximum = Vec3::splat(f32::NEG_INFINITY);
    let mut meshes = MeshBounds::default();
    for object in scene.objects.iter().filter(|object| {
        object.visible
            && object.layers.intersects(mask)
            && ids.map_or(object.renderable, |ids| ids.contains(&object.id))
    }) {
        if let Some((min, max)) = object_world_bounds(object, assets, &mut meshes) {
            minimum = minimum.min(min);
            maximum = maximum.max(max);
        }
    }
    if !finite(minimum) || !finite(maximum) {
        return None;
    }
    Some((
        (minimum + maximum) * 0.5,
        (maximum - minimum).length() * 0.5,
    ))
}

fn finite(point: Vec3) -> bool {
    point.x.is_finite() && point.y.is_finite() && point.z.is_finite()
}

/// 资产顶点和拾取面为对象局部坐标；拾取路径保持世界坐标语义。
fn object_world_bounds<'a>(
    object: &CanvasSceneObject,
    assets: &'a RenderAssetSnapshot,
    meshes: &mut MeshBounds<'a>,
) -> Option<(Vec3, Vec3)> {
    let transform = object_transform(object);
    let mut minimum = Vec3::splat(f32::INFINITY);
    let mut maximum = Vec3::splat(f32::NEG_INFINITY);
    let mut include = |point: Vec3| {
        if finite(point) {
            minimum = minimum.min(point);
            maximum = maximum.max(point);
        }
    };
    if let Some(mesh) = object
        .mesh_asset
        .as_deref()
        .and_then(|key| assets.mesh(key))
    {
        // 仿射变换后的局部AABB八角包住实际几何。旋转时允许多留白，不能裁掉顶点。
        let (min, max) = meshes.get(mesh)?;
        for x in [min.x, max.x] {
            for y in [min.y, max.y] {
                for z in [min.z, max.z] {
                    include(transform_point(transform, [x, y, z]));
                }
            }
        }
    } else if !object.pick_path.is_empty() || !object.pick_triangles.is_empty() {
        for point in &object.pick_path {
            include(Vec3::new(point[0], point[1], point[2]));
        }
        for point in object.pick_triangles.iter().flatten() {
            include(transform_point(transform, *point));
        }
    } else {
        let (min, max) = super::primitive_geometry::local_bounds(object.shape);
        for x in [min[0], max[0]] {
            for y in [min[1], max[1]] {
                for z in [min[2], max[2]] {
                    include(transform_point(transform, [x, y, z]));
                }
            }
        }
    }
    (finite(minimum) && finite(maximum)).then_some((minimum, maximum))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod reuse_tests;
