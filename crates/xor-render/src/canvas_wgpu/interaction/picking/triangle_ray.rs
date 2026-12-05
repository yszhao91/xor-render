//! 实例局部射线投影与三角窄相唯一适配；作者三角和真实网格共享数值内核。
use super::*;
use rcmg_game::DVec3;
use rcmg_geometry::ray_query::{ray_triangle, Ray3};

pub(super) fn surface_geometry(
    ray: &Ray,
    object: &CanvasSceneObject,
    meshes: Option<crate::canvas_wgpu::scene::reference_meshes::ReferenceMeshQuery<'_>>,
) -> Option<(f32, Option<[[f32; 3]; 3]>)> {
    if !object.pick_triangles.is_empty() {
        let (parameter, slot) = intersect_pick_triangles_with_index(ray, object)?;
        return Some((parameter, object.pick_triangles.get(slot).copied()));
    }
    let Some(key) = object.mesh_asset.as_deref() else {
        return Some((intersect_object(ray, object)?, None));
    };
    let mesh = meshes?.mesh(key)?;
    let ray = TriangleRay::new(ray, object)?;
    let candidates = mesh.candidates(ray.origin, ray.direction)?;
    let (parameter, slot) = ray.intersect(
        candidates
            .into_iter()
            .filter_map(|slot| mesh.triangle(slot).map(|triangle| (slot, triangle))),
    )?;
    Some((parameter, mesh.triangle(slot)))
}

pub(super) struct TriangleRay {
    pub origin: Vec3,
    pub direction: Vec3,
    local: Ray3,
    length: f64,
}

impl TriangleRay {
    pub(super) fn new(ray: &Ray, object: &CanvasSceneObject) -> Option<Self> {
        // 复用公共TRS逆，避免四阶行列式在合法极小/极大尺度下溢或溢出。
        // 不可表示的局部射线仍拒绝；此数值资格不代替来源/可见覆盖准入。
        let inverse = object_transform(object).try_inverse_trs(1.0e-5).ok()?;
        let origin = inverse * Vec4::new(ray.origin.x, ray.origin.y, ray.origin.z, 1.);
        let direction = inverse * Vec4::new(ray.direction.x, ray.direction.y, ray.direction.z, 0.);
        let origin = Vec3::new(origin.x, origin.y, origin.z);
        let direction = Vec3::new(direction.x, direction.y, direction.z);
        let convert = |p: Vec3| DVec3::new(p.x as f64, p.y as f64, p.z as f64);
        let d = convert(direction);
        Some(Self {
            origin,
            direction,
            local: Ray3::new(convert(origin), d).ok()?,
            length: d.x.hypot(d.y).hypot(d.z),
        })
    }

    pub(super) fn intersect(
        &self,
        triangles: impl Iterator<Item = (usize, [[f32; 3]; 3])>,
    ) -> Option<(f32, usize)> {
        triangles
            .filter_map(|(slot, triangle)| {
                #[cfg(test)]
                super::work::triangle();
                let [a, b, c] = triangle.map(|p| DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64));
                let hit = ray_triangle(&self.local, a, b, c).ok()??;
                // 恢复世界原ray参数；非均匀和镜像TRS下仍与其它对象共同排序。
                let parameter = (hit.distance / self.length) as f32;
                (parameter.is_finite() && parameter > 0.).then_some((parameter, slot))
            })
            .min_by(|left, right| {
                left.0
                    .total_cmp(&right.0)
                    .then_with(|| left.1.cmp(&right.1))
            })
    }
}
