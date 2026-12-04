//! 内置几何唯一尺寸合同；网格生成和构图查询共用，不能猜所有形状都是单位盒。
use crate::canvas_scene::CanvasSceneShape;

pub(super) const CUBE_SIZE: f32 = 2.0;
pub(super) const SPHERE_RADIUS: f32 = 1.0;
pub(super) const PLANE_SIZE: f32 = 1.0;

/// 返回生成器对应的保守局部范围；平面厚度为零，不人为加入高度。
pub(super) fn local_bounds(shape: CanvasSceneShape) -> ([f32; 3], [f32; 3]) {
    let half = match shape {
        CanvasSceneShape::Cube => [CUBE_SIZE * 0.5; 3],
        CanvasSceneShape::Sphere => [SPHERE_RADIUS; 3],
        CanvasSceneShape::Plane => [PLANE_SIZE * 0.5, 0., PLANE_SIZE * 0.5],
    };
    (half.map(|axis| -axis), half)
}
