//! 最近显示三角的有限接触证书；不按距离、公差或同owner放行。
use super::*;
use crate::canvas_scene::CanvasSurfaceSample;

pub(super) fn triangle_contacts_sample(
    object: &CanvasSceneObject,
    triangle: [[f32; 3]; 3],
    sample: CanvasSurfaceSample,
) -> bool {
    let matrix = object_transform(object);
    let triangle = triangle.map(|p| {
        let p = matrix * Vec4::new(p[0], p[1], p[2], 1.);
        [p.x, p.y, p.z]
    });
    match sample {
        CanvasSurfaceSample::Point(point) => triangle.contains(&point),
        CanvasSurfaceSample::Segment {
            endpoints: [a, b], ..
        } => {
            // 三角任意两个不同顶点之间都是真实显示边；反向来源保持同一几何证书。
            a != b && triangle.contains(&a) && triangle.contains(&b)
        }
    }
}
