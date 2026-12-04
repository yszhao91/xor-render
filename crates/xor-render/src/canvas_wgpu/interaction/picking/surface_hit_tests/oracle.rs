//! 冻结前完整全扫控制流；借相同旧窄相，不借新SurfaceHit或新nearest分派。
use super::*;

pub(super) fn legacy(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    pointer: [f32; 2],
    aspect: f32,
) -> CanvasInputOutcome {
    let (ray, maximum_distance) = camera.ray_segment(pointer, aspect);
    let mut result = CanvasInputOutcome {
        selection_ray: Some(crate::canvas_scene::CanvasSelectionRay {
            origin: [ray.origin.x, ray.origin.y, ray.origin.z],
            direction: [ray.direction.x, ray.direction.y, ray.direction.z],
            maximum_distance,
        }),
        ..Default::default()
    };
    if !scene.terrain_bindings.is_empty()
        || !scene.particle_emitters.is_empty()
        || !scene.hlod_groups.is_empty()
    {
        result.pointer_surface_blocked_reason =
            Some("当前三维Surface查询尚未覆盖terrain/particle/HLOD，不能确认前景".into());
        return result;
    }
    if let Some(object) = scene.objects.iter().find(|object| {
        work::coverage_object();
        super::super::super::eligibility::visible_surface_eligible(scene, object, camera.mask())
            && (!object.pick_path.is_empty()
                || (object.mesh_asset.is_some() && object.pick_triangles.is_empty())
                || object.wind.is_some())
    }) {
        result.picked_object_id = Some(object.id.clone());
        result.pointer_surface_blocked_reason =
            Some("可见几何缺少同版真实Surface拾取或带未支持形变；禁止猜测前景".into());
        return result;
    }
    let (_, maximum) = camera.ray_segment(pointer, aspect);
    let ray_length = (ray.direction.x as f64)
        .hypot(ray.direction.y as f64)
        .hypot(ray.direction.z as f64);
    let winner = scene
        .objects
        .iter()
        .filter(|object| {
            work::surface_object();
            super::super::super::eligibility::visible_surface_eligible(scene, object, camera.mask())
                && object.pick_path.is_empty()
        })
        .filter_map(|object| {
            let parameter = if object.pick_triangles.is_empty() {
                intersect_object(&ray, object)
            } else {
                intersect_pick_triangles(&ray, object)
            }?;
            let distance = parameter as f64 * ray_length;
            (distance.is_finite() && distance > 0.0 && distance <= maximum as f64)
                .then_some((object, distance))
        })
        .min_by(|left, right| {
            left.1
                .total_cmp(&right.1)
                .then_with(|| left.0.id.cmp(&right.0.id))
        })
        .map(|(object, _)| object);
    if let Some(object) = winner {
        result.picked_object_id = Some(object.id.clone());
        result.picked_world_position = picked_surface_world_position(&ray, object);
        if !object.selectable {
            result.pointer_surface_blocked_reason =
                Some("最近可见Surface不可编辑，禁止穿过前景".into());
        }
    }
    result
}
