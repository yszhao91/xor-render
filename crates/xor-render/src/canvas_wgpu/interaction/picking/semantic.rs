//! 自动化与无障碍使用精确可命中位置，不使用可能位于孔洞的对象原点。
use super::*;

pub(in crate::canvas_wgpu) fn semantic_target_position(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    object_id: &str,
    aspect_ratio: f32,
) -> Option<[f32; 2]> {
    let object = scene.objects.iter().find(|object| {
        object.id == object_id && super::super::eligible(scene, object, camera.mask())
    })?;
    if let Some(point) = semantic_pick_point(object) {
        return camera
            .project(vec3(point), aspect_ratio)
            .filter(|pointer| target_hit(camera, scene, object_id, *pointer, aspect_ratio));
    }
    if object.pick_path.len() >= 2 {
        let mut candidates = object
            .pick_path
            .windows(2)
            .filter_map(|segment| {
                let midpoint = (vec3(segment[0]) + vec3(segment[1])) * 0.5;
                let projected = camera.project(midpoint, aspect_ratio)?;
                viewport_score(projected, aspect_ratio).map(|score| (projected, score))
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| left.1.total_cmp(&right.1));
        return candidates
            .into_iter()
            .map(|(projected, _)| projected)
            .find(|pointer| target_hit(camera, scene, object_id, *pointer, aspect_ratio));
    }
    if !object.pick_triangles.is_empty() {
        let transform = object_transform(object);
        let mut candidates = object
            .pick_triangles
            .iter()
            .filter_map(|triangle| {
                let local = (vec3(triangle[0]) + vec3(triangle[1]) + vec3(triangle[2])) / 3.0;
                let world = transform * Vec4::new(local.x, local.y, local.z, 1.0);
                let projected =
                    camera.project(Vec3::new(world.x, world.y, world.z), aspect_ratio)?;
                viewport_score(projected, aspect_ratio).map(|score| (projected, score))
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| left.1.total_cmp(&right.1));
        return candidates
            .into_iter()
            .map(|(projected, _)| projected)
            .find(|pointer| target_hit(camera, scene, object_id, *pointer, aspect_ratio));
    }
    camera
        .project(vec3(object.position), aspect_ratio)
        .filter(|pointer| target_hit(camera, scene, object_id, *pointer, aspect_ratio))
}

pub(super) fn target_hit(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    object_id: &str,
    pointer: [f32; 2],
    aspect_ratio: f32,
) -> bool {
    let ray = camera.ray(pointer, aspect_ratio);
    pick_object(camera, scene, &ray, pointer, aspect_ratio)
        .is_some_and(|object| object.id == object_id)
}

pub(super) fn viewport_score(point: [f32; 2], aspect_ratio: f32) -> Option<f32> {
    ((0.0..=1.0).contains(&point[0]) && (0.0..=1.0).contains(&point[1])).then(|| {
        let x = (point[0] - 0.5) * aspect_ratio;
        let y = point[1] - 0.5;
        x * x + y * y
    })
}
