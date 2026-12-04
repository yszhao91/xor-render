//! 工作平面、球体与精确三角射线数学。
use super::*;

pub(in crate::canvas_wgpu) fn project_workplane(
    camera: impl InteractionCamera,
    pointer: [f32; 2],
    aspect_ratio: f32,
    origin: [f32; 3],
    normal: [f32; 3],
) -> Option<[f32; 3]> {
    let ray = camera.ray(pointer, aspect_ratio);
    let origin = vec3(origin);
    let normal = vec3(normal).normalize_or_zero();
    let denominator = ray.direction.dot(normal);
    if denominator.abs() <= 1.0e-6 {
        return None;
    }
    let distance = (origin - ray.origin).dot(normal) / denominator;
    if distance <= 0.0 {
        return None;
    }
    let point = ray.point_at(distance);
    Some([point.x, point.y, point.z])
}

pub(super) fn intersect_object(ray: &Ray, object: &CanvasSceneObject) -> Option<f32> {
    use xor_math::{
        geometry::{ray_aabb, ray_plane, ray_sphere, Ray3},
        DVec3,
    };
    if object.mesh_asset.is_some() {
        // 资源身份的shape只是兼容占位；真实命中来自pick几何或同版GPU对象ID。
        return None;
    }
    let matrix = object_transform(object);
    let inverse = matrix.try_inverse_trs(1.0e-5).ok()?;
    let origin = inverse * Vec4::new(ray.origin.x, ray.origin.y, ray.origin.z, 1.0);
    let direction = inverse * Vec4::new(ray.direction.x, ray.direction.y, ray.direction.z, 0.0);
    let local = Ray3::new(
        DVec3::new(origin.x as f64, origin.y as f64, origin.z as f64),
        DVec3::new(direction.x as f64, direction.y as f64, direction.z as f64),
    )
    .ok()?;
    // 仅投影内置规范几何；射线相交正文由同一公共数值内核实现。
    let hit = match object.shape {
        CanvasSceneShape::Cube => {
            ray_aabb(&local, DVec3::new(-1., -1., -1.), DVec3::new(1., 1., 1.))
        }
        CanvasSceneShape::Sphere => ray_sphere(&local, DVec3::new(0., 0., 0.), 1.),
        CanvasSceneShape::Plane => {
            ray_plane(&local, DVec3::new(0., 0., 0.), DVec3::new(0., 1., 0.))
        }
    }
    .ok()??;
    if object.shape == CanvasSceneShape::Plane
        && (hit.point.x.abs() > 0.5 + 4.0 * f32::EPSILON as f64
            || hit.point.z.abs() > 0.5 + 4.0 * f32::EPSILON as f64)
    {
        return None;
    }
    // 局部Ray3会归一化；必须恢复世界点，再换回原ray参数，不能比较局部距离。
    let world = matrix
        * Vec4::new(
            hit.point.x as f32,
            hit.point.y as f32,
            hit.point.z as f32,
            1.,
        );
    let delta = DVec3::new(
        world.x as f64 - ray.origin.x as f64,
        world.y as f64 - ray.origin.y as f64,
        world.z as f64 - ray.origin.z as f64,
    );
    let direction = DVec3::new(
        ray.direction.x as f64,
        ray.direction.y as f64,
        ray.direction.z as f64,
    );
    let parameter = delta.dot(direction) / direction.dot(direction);
    (parameter.is_finite() && parameter > 0.0 && parameter <= f32::MAX as f64)
        .then_some(parameter as f32)
}

pub(super) fn distance_to_screen_segment(
    point: [f32; 2],
    start: [f32; 2],
    end: [f32; 2],
    aspect_ratio: f32,
) -> f32 {
    let point = [point[0] * aspect_ratio, point[1]];
    let start = [start[0] * aspect_ratio, start[1]];
    let end = [end[0] * aspect_ratio, end[1]];
    let segment = [end[0] - start[0], end[1] - start[1]];
    let length_squared = dot2(segment, segment);
    if length_squared <= 1.0e-8 {
        return length2([point[0] - start[0], point[1] - start[1]]);
    }
    let offset = [point[0] - start[0], point[1] - start[1]];
    let t = (dot2(offset, segment) / length_squared).clamp(0.0, 1.0);
    length2([
        point[0] - (start[0] + segment[0] * t),
        point[1] - (start[1] + segment[1] * t),
    ])
}

/// 兼容参数入口只投影同一次相交结果，不增加第二次三角遍历。
pub(super) fn intersect_pick_triangles(ray: &Ray, object: &CanvasSceneObject) -> Option<f32> {
    intersect_pick_triangles_with_index(ray, object).map(|hit| hit.0)
}

/// 原f32参数排序附带实际胜出三角槽；相同参数的既有先后关系保持不变。
pub(super) fn intersect_pick_triangles_with_index(
    ray: &Ray,
    object: &CanvasSceneObject,
) -> Option<(f32, usize)> {
    super::triangle_ray::TriangleRay::new(ray, object)?
        .intersect(object.pick_triangles.iter().copied().enumerate())
}

pub(super) fn screen_distance(left: [f32; 2], right: [f32; 2], aspect_ratio: f32) -> f32 {
    length2([(left[0] - right[0]) * aspect_ratio, left[1] - right[1]])
}

pub(super) fn dot2(left: [f32; 2], right: [f32; 2]) -> f32 {
    left[0] * right[0] + left[1] * right[1]
}

pub(super) fn length2(value: [f32; 2]) -> f32 {
    dot2(value, value).sqrt()
}

pub(super) fn vec3(value: [f32; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}

#[cfg(test)]
#[path = "ray/scale_tests.rs"]
mod scale_tests;
