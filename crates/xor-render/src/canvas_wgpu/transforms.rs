//! 实例、拾取与 Delta 共用的空间变换语义。

use crate::canvas_scene::CanvasSceneObject;
use rcmg_core::Mat4;
use rcmg_game::{Vec3, Vec4};

pub(crate) fn object_transform(object: &CanvasSceneObject) -> Mat4 {
    instance_transform(object.position, object.rotation_degrees, object.scale)
}

pub(super) use crate::canvas_scene::transform::instance_transform;

pub(crate) fn transform_point(transform: Mat4, position: [f32; 3]) -> Vec3 {
    let point = transform * Vec4::new(position[0], position[1], position[2], 1.0);
    Vec3::new(point.x, point.y, point.z)
}

pub(super) fn matrix_is_finite(matrix: Mat4) -> bool {
    [
        matrix.x_axis.to_array(),
        matrix.y_axis.to_array(),
        matrix.z_axis.to_array(),
        matrix.w_axis.to_array(),
    ]
    .iter()
    .flatten()
    .all(|value| value.is_finite())
}

/// 世界空间拾取折线随位姿 Delta 同步，避免 GPU 移动后拾取仍留在旧位置。
/// 路径内容/拓扑的独立修改仍使用完整源快照；这里仅作用旧→新仿射变换。
pub(super) fn moved_pick_path(
    object: &CanvasSceneObject,
    position: [f32; 3],
    rotation: [f32; 3],
    scale: [f32; 3],
) -> Result<Vec<[f32; 3]>, &'static str> {
    let inverse = object_transform(object).inverse();
    let delta = instance_transform(position, rotation, scale) * inverse;
    if !matrix_is_finite(inverse) || !matrix_is_finite(delta) {
        return Err("拾取路径位姿必须有限且旧变换可逆");
    }
    object
        .pick_path
        .iter()
        .map(|&point| {
            let moved = {
                let p = transform_point(delta, point);
                [p.x, p.y, p.z]
            };
            if moved.iter().all(|value| value.is_finite()) {
                Ok(moved)
            } else {
                Err("位姿变换后的拾取路径必须有限")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_scene::CanvasSceneShape;

    #[test]
    fn world_pick_path_follows_rotated_nonuniform_instance_and_rejects_singular_source() {
        let mut object = CanvasSceneObject::new("edge", CanvasSceneShape::Cube);
        object.position = [4.0, 2.0, -1.0];
        object.rotation_degrees = [15.0, 30.0, -20.0];
        object.scale = [2.0, 0.5, 3.0];
        let local = [[0.1, 0.2, 0.3], [2.0, -1.0, 0.0]];
        object.pick_path = local
            .iter()
            .map(|&p| {
                let q = transform_point(object_transform(&object), p);
                [q.x, q.y, q.z]
            })
            .collect();
        let next = instance_transform([8.0, 1.0, 2.0], [50.0, -30.0, 90.0], [1.0, 2.0, 0.5]);
        let moved = moved_pick_path(
            &object,
            [8.0, 1.0, 2.0],
            [50.0, -30.0, 90.0],
            [1.0, 2.0, 0.5],
        )
        .unwrap();
        for (actual, point) in moved.iter().zip(local) {
            let expected = {
                let p = transform_point(next, point);
                [p.x, p.y, p.z]
            };
            for axis in 0..3 {
                assert!((actual[axis] - expected[axis]).abs() < 1e-5);
            }
        }
        object.scale = [0.0; 3];
        assert!(moved_pick_path(&object, [0.0; 3], [0.0; 3], [1.0; 3]).is_err());
    }
}
