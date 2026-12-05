//! 只读指针查询复用原相机射线和对象拾取，不创建选择/Gizmo/导航手势。
use super::*;

pub(in crate::canvas_wgpu) fn pointer_target(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    pointer: [f32; 2],
    aspect: f32,
) -> CanvasInputOutcome {
    let (ray, maximum_distance) = camera.ray_segment(pointer, aspect);
    let picked = pick_object(camera, scene, &ray, pointer, aspect);
    CanvasInputOutcome {
        selection_ray: Some(CanvasSelectionRay {
            origin: [ray.origin.x, ray.origin.y, ray.origin.z],
            direction: [ray.direction.x, ray.direction.y, ray.direction.z],
            maximum_distance,
        }),
        picked_object_id: picked.map(|object| object.id.clone()),
        picked_world_position: picked.and_then(|object| picked_world_position(&ray, object)),
        ..Default::default()
    }
}

/// 只在已验证目标视口后附加真实像素上下文；复用原一次对象查询和原射线数学。
pub(in crate::canvas_wgpu) fn pointer_target_with_pixel_context(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    context: &crate::canvas_scene::CanvasPixelQueryContext,
) -> CanvasInputOutcome {
    let rect = context.rect();
    let aspect = rect.width as f32 / rect.height as f32;
    let pointer = context.pointer();
    let (main_ray, maximum_distance) = camera.ray_segment(pointer, aspect);
    let picked = pick_object_with_geometry(
        camera,
        scene,
        &main_ray,
        pointer,
        PointerGeometry::Pixels(context),
    );
    let mut outcome = CanvasInputOutcome {
        selection_ray: Some(CanvasSelectionRay {
            origin: [main_ray.origin.x, main_ray.origin.y, main_ray.origin.z],
            direction: [
                main_ray.direction.x,
                main_ray.direction.y,
                main_ray.direction.z,
            ],
            maximum_distance,
        }),
        picked_object_id: picked.map(|object| object.id.clone()),
        picked_world_position: picked.and_then(|object| picked_world_position(&main_ray, object)),
        ..Default::default()
    };
    let (ray, maximum_distance) = camera.ray_segment(context.adjacent_pointer(), aspect);
    outcome.selection_tolerance_ray = Some(CanvasSelectionRay {
        origin: [ray.origin.x, ray.origin.y, ray.origin.z],
        direction: [ray.direction.x, ray.direction.y, ray.direction.z],
        maximum_distance,
    });
    outcome.pointer_pixel_context = Some(context.clone());
    outcome
}

/// 真实可见Surface最近深度；不可选前景或覆盖不足明确Blocked，不回后景。
/// 不使用草图控点/屏幕路径优先级，也不将无三角资源伪装成基础shape。
pub(in crate::canvas_wgpu) fn front_surface_target(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    pointer: [f32; 2],
    aspect: f32,
) -> CanvasInputOutcome {
    front_surface_target_with_sample(camera, scene, pointer, aspect, None).0
}

/// 与兼容入口共享完整前景政策/一次窄相；可选见证只核胜出三角的常数项。
pub(in crate::canvas_wgpu) fn front_surface_target_with_sample(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    pointer: [f32; 2],
    aspect: f32,
    sample: Option<crate::canvas_scene::CanvasSurfaceSample>,
) -> (CanvasInputOutcome, bool) {
    front_surface_target_with_reference(camera, scene, pointer, aspect, sample, false, None)
}

/// 参考取点和编辑命中共用一次遍历；只读参考不授予选择/作者权限。
pub(in crate::canvas_wgpu) fn front_surface_target_with_reference(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    pointer: [f32; 2],
    aspect: f32,
    sample: Option<crate::canvas_scene::CanvasSurfaceSample>,
    reference: bool,
    meshes: Option<crate::canvas_wgpu::scene::reference_meshes::ReferenceMeshQuery<'_>>,
) -> (CanvasInputOutcome, bool) {
    let (ray, maximum_distance) = camera.ray_segment(pointer, aspect);
    let mut result = CanvasInputOutcome {
        selection_ray: Some(CanvasSelectionRay {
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
        return (result, false);
    }
    if let Some(object) = scene.objects.iter().find(|object| {
        #[cfg(test)]
        picking::work::coverage_object();
        eligibility::visible_surface_eligible(scene, object, camera.mask())
            && (!object.pick_path.is_empty()
                || (object.pick_triangles.is_empty()
                    && object
                        .mesh_asset
                        .as_deref()
                        .is_some_and(|key| meshes.and_then(|meshes| meshes.mesh(key)).is_none()))
                || object.wind.is_some())
    }) {
        result.picked_object_id = Some(object.id.clone());
        result.pointer_surface_blocked_reason =
            Some("可见几何缺少同版真实Surface拾取或带未支持形变；禁止猜测前景".into());
        return (result, false);
    }
    let mut contact = false;
    if let Some(hit) = pick_front_surface(camera, scene, &ray, pointer, aspect, meshes) {
        contact = sample.is_some_and(|sample| hit.contacts_sample(sample));
        let object = hit.object;
        result.picked_object_id = Some(object.id.clone());
        result.picked_world_position = Some(hit.world_position(&ray));
        if !reference && !object.selectable {
            result.pointer_surface_blocked_reason =
                Some("最近可见Surface不可编辑，禁止穿过前景".into());
        }
    }
    (result, contact)
}

#[cfg(test)]
mod tests;
