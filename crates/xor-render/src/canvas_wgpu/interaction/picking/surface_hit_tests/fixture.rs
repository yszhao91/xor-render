//! 同一不可变三角Arc/独立Arc与实例姿态；不构造另一个拾取算法。
use super::*;
use std::sync::Arc;

pub(super) fn camera(perspective: bool) -> OrbitCamera {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0., 0., 10.],
        rotation_degrees: [0.; 3],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        projection: if perspective {
            crate::canvas_scene::CanvasProjection::Perspective {
                vertical_fov_degrees: 60.,
                near: 0.1,
                far: 100.,
            }
        } else {
            crate::canvas_scene::CanvasProjection::Orthographic {
                vertical_size: 8.,
                near: 0.1,
                far: 100.,
            }
        },
    });
    camera
}
pub(super) fn scene(count: usize, shared: bool, transformed: bool) -> CanvasSceneSnapshot {
    let triangles = Arc::new(
        (0..64)
            .map(|at| {
                let z = -(at as f32) * 0.015625;
                [[-1., -1., z], [1., -1., z], [0., 1., z]]
            })
            .collect::<Vec<_>>(),
    );
    let objects = (0..count)
        .map(|at| {
            let mut object =
                CanvasSceneObject::new(format!("surface-{at:04}"), CanvasSceneShape::Cube);
            object.mesh_asset = Some("actual-pick-triangles".into());
            object.pick_triangles = if shared {
                triangles.clone()
            } else {
                Arc::new((*triangles).clone())
            };
            object.position = [at as f32 * 8., 0., 2.];
            if transformed {
                object.rotation_degrees = [15., -20., 30.];
                object.scale = [-2., 0.75, 1.5];
            }
            object
        })
        .collect();
    CanvasSceneSnapshot {
        objects,
        ..Default::default()
    }
}
