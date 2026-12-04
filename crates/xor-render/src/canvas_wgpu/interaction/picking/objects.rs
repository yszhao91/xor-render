//! 对象拾取、控制点与曲线路径命中。
use super::*;

pub(in crate::canvas_wgpu::interaction) fn pick_object<'a>(
    camera: impl InteractionCamera,
    scene: &'a CanvasSceneSnapshot,
    ray: &Ray,
    pointer: [f32; 2],
    aspect_ratio: f32,
) -> Option<&'a CanvasSceneObject> {
    pick_object_with_geometry(
        camera,
        scene,
        ray,
        pointer,
        super::super::PointerGeometry::Legacy(aspect_ratio),
    )
}

/// 像素与兼容入口只有单位适配区别；遍历、优先级与Surface命中保持唯一。
pub(in crate::canvas_wgpu::interaction) fn pick_object_with_geometry<'a>(
    camera: impl InteractionCamera,
    scene: &'a CanvasSceneSnapshot,
    ray: &Ray,
    pointer: [f32; 2],
    geometry: super::super::PointerGeometry<'_>,
) -> Option<&'a CanvasSceneObject> {
    let aspect_ratio = geometry.aspect();
    // 控制点优先于曲线，保证“端点 -> 端点 -> 重合”这类 CAD 基本流程。
    let control_point = scene
        .objects
        .iter()
        .filter(|object| super::super::eligible(scene, object, camera.mask()))
        .filter_map(|object| {
            let point = semantic_pick_point(object)?;
            let projected = camera.project(vec3(point), aspect_ratio)?;
            let distance = screen_distance(pointer, projected, aspect_ratio);
            (distance <= geometry.radius(CONTROL_POINT_PICK_RADIUS)).then_some((object, distance))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(object, _)| object);
    if control_point.is_some() {
        return control_point;
    }

    // 草图边按实际轨迹的屏幕描边命中。圆弧和圆不形成可选填充区域，
    // 固定屏幕容差经相机投影后会随缩放换算为不同的模型空间容差。
    let curve = scene
        .objects
        .iter()
        .filter(|object| {
            super::super::eligible(scene, object, camera.mask()) && object.pick_path.len() >= 2
        })
        .filter_map(|object| {
            let distance = projected_path_distance(camera, object, pointer, aspect_ratio)?;
            (distance <= geometry.radius(CURVE_PICK_RADIUS)).then_some((object, distance))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(object, _)| object);
    if curve.is_some() {
        return curve;
    }

    pick_surface(
        camera,
        scene,
        ray,
        pointer,
        aspect_ratio,
        SurfaceScope::Selectable,
    )
    .map(|hit| hit.object)
}

#[derive(Clone, Copy)]
enum SurfaceScope<'a> {
    Selectable,
    Rendered(Option<crate::canvas_wgpu::scene::reference_meshes::ReferenceMeshQuery<'a>>),
}

/// 只借本次快照与原窄相参数；不缓存作者、三角表或第二个拾取结果。
pub(in crate::canvas_wgpu::interaction) struct SurfaceHit<'a> {
    pub object: &'a CanvasSceneObject,
    parameter: f32,
    triangle: Option<[[f32; 3]; 3]>,
}
impl SurfaceHit<'_> {
    /// 只核实际胜出三角，不能按owner全表寻找另一个相接三角。
    pub fn contacts_sample(&self, sample: crate::canvas_scene::CanvasSurfaceSample) -> bool {
        self.object.selectable
            && self.triangle.is_some_and(|triangle| {
                super::surface_sample::triangle_contacts_sample(self.object, triangle, sample)
            })
    }
    /// 沿原公共Ray算序求世界点，避免对胜出mesh再次扫描全部三角。
    pub fn world_position(&self, ray: &Ray) -> [f32; 3] {
        let point = ray.point_at(self.parameter);
        [point.x, point.y, point.z]
    }
}

/// 仅切换可见Surface策略；深度、近远裁剪和相交仍复用下方唯一正文。
pub(in crate::canvas_wgpu::interaction) fn pick_front_surface<'a>(
    camera: impl InteractionCamera,
    scene: &'a CanvasSceneSnapshot,
    ray: &Ray,
    pointer: [f32; 2],
    aspect_ratio: f32,
    meshes: Option<crate::canvas_wgpu::scene::reference_meshes::ReferenceMeshQuery<'_>>,
) -> Option<SurfaceHit<'a>> {
    pick_surface(
        camera,
        scene,
        ray,
        pointer,
        aspect_ratio,
        SurfaceScope::Rendered(meshes),
    )
}

fn pick_surface<'a>(
    camera: impl InteractionCamera,
    scene: &'a CanvasSceneSnapshot,
    ray: &Ray,
    pointer: [f32; 2],
    aspect_ratio: f32,
    scope: SurfaceScope<'_>,
) -> Option<SurfaceHit<'a>> {
    let meshes = match scope {
        SurfaceScope::Rendered(meshes) => meshes,
        SurfaceScope::Selectable => None,
    };
    // 三角表面与内置几何必须共同按世界距离比较；前景基本体不能被后方mesh穿透。
    let (_, maximum) = camera.ray_segment(pointer, aspect_ratio);
    let ray_length = (ray.direction.x as f64)
        .hypot(ray.direction.y as f64)
        .hypot(ray.direction.z as f64);
    scene
        .objects
        .iter()
        .filter(|object| {
            #[cfg(test)]
            super::work::surface_object();
            (match scope {
                SurfaceScope::Selectable => super::super::eligible(scene, object, camera.mask()),
                SurfaceScope::Rendered(_) => super::super::eligibility::visible_surface_eligible(
                    scene,
                    object,
                    camera.mask(),
                ),
            }) && object.pick_path.is_empty()
        })
        .filter_map(|object| {
            let (parameter, triangle) = super::triangle_ray::surface_geometry(ray, object, meshes)?;
            let distance = parameter as f64 * ray_length;
            (distance.is_finite() && distance > 0.0 && distance <= maximum as f64).then_some((
                SurfaceHit {
                    object,
                    parameter,
                    triangle,
                },
                distance,
            ))
        })
        .min_by(|left, right| {
            left.1
                .total_cmp(&right.1)
                .then_with(|| left.0.object.id.cmp(&right.0.object.id))
        })
        .map(|(hit, _)| hit)
}

pub(in crate::canvas_wgpu::interaction) fn picked_world_position(
    ray: &Ray,
    object: &CanvasSceneObject,
) -> Option<[f32; 3]> {
    if let Some(point) = semantic_pick_point(object) {
        return Some(point);
    }
    if object.pick_path.len() >= 2 {
        return closest_path_point(ray, &object.pick_path);
    }
    picked_surface_world_position(ray, object)
}

/// 最近Surface结果只使用原几何交点，不套用控点名称或路径语义。
pub(in crate::canvas_wgpu::interaction) fn picked_surface_world_position(
    ray: &Ray,
    object: &CanvasSceneObject,
) -> Option<[f32; 3]> {
    let distance = if object.pick_triangles.is_empty() {
        intersect_object(ray, object)
    } else {
        intersect_pick_triangles(ray, object)
    }?;
    let point = ray.origin + ray.direction * distance;
    Some([point.x, point.y, point.z])
}

pub(super) fn projected_path_distance(
    camera: impl InteractionCamera,
    object: &CanvasSceneObject,
    pointer: [f32; 2],
    aspect_ratio: f32,
) -> Option<f32> {
    object
        .pick_path
        .windows(2)
        .filter_map(|segment| {
            let start = camera.project(vec3(segment[0]), aspect_ratio)?;
            let end = camera.project(vec3(segment[1]), aspect_ratio)?;
            Some(distance_to_screen_segment(
                pointer,
                start,
                end,
                aspect_ratio,
            ))
        })
        .min_by(f32::total_cmp)
}

pub(super) fn is_control_point(id: &str) -> bool {
    id.rsplit_once('@')
        .is_some_and(|(_, subelement)| matches!(subelement, "whole" | "start" | "end" | "center"))
}

pub(super) fn semantic_pick_point(object: &CanvasSceneObject) -> Option<[f32; 3]> {
    match object.pick_path.as_slice() {
        [point] => Some(*point),
        _ if is_control_point(&object.id) => Some(object.position),
        _ => None,
    }
}

pub(super) fn closest_path_point(ray: &Ray, path: &[[f32; 3]]) -> Option<[f32; 3]> {
    let origin = ray.origin;
    let direction = ray.direction;
    let ray_length_squared = direction.dot(direction);
    if ray_length_squared <= 1.0e-12 {
        return None;
    }
    path.windows(2)
        .filter_map(|segment| {
            let start = vec3(segment[0]);
            let edge = vec3(segment[1]) - start;
            let edge_length_squared = edge.dot(edge);
            if edge_length_squared <= 1.0e-12 {
                return None;
            }
            let offset = origin - start;
            let cross = direction.dot(edge);
            let ray_offset = direction.dot(offset);
            let edge_offset = edge.dot(offset);
            let denominator = ray_length_squared * edge_length_squared - cross * cross;
            let parameter = if denominator.abs() <= 1.0e-12 {
                (edge_offset / edge_length_squared).clamp(0.0, 1.0)
            } else {
                ((ray_length_squared * edge_offset - cross * ray_offset) / denominator)
                    .clamp(0.0, 1.0)
            };
            let point = start + edge * parameter;
            let ray_parameter = ((point - origin).dot(direction) / ray_length_squared).max(0.0);
            let ray_point = origin + direction * ray_parameter;
            Some((point, point.distance_squared(ray_point)))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(point, _)| [point.x, point.y, point.z])
}
