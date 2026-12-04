//! 快照变化与旧序列化兼容测试。
use std::sync::Arc;

use super::*;

fn scene() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        particle_emitters: Vec::new(),
        terrain_bindings: Vec::new(),
        hlod_groups: Default::default(),
        reflection_probes: Default::default(),
        environment: Default::default(),
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        lights: vec![CanvasSceneLight::new("key", CanvasLightKind::Directional)],
        camera: Some(CanvasSceneCamera {
            cull_mask: CanvasLayerMask::ALL,
            position: [0.0, 0.0, 5.0],
            rotation_degrees: [0.0; 3],
            target: Some([0.0; 3]),
            up: Some([0.0, 1.0, 0.0]),
            projection: CanvasProjection::Perspective {
                vertical_fov_degrees: 45.0,
                near: 0.1,
                far: 100.0,
            },
        }),
    }
}

#[test]
fn picking_metadata_does_not_invalidate_gpu_scene() {
    let current = scene();
    let mut next = current.clone();
    next.objects[0].selectable = false;
    next.objects[0].pick_path.push([1.0, 2.0, 3.0]);
    Arc::make_mut(&mut next.objects[0].pick_triangles).push([
        [0.0; 3],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    ]);

    assert_eq!(current.changes_to(&next), CanvasSceneChanges::default());
    assert_ne!(current, next);
}

#[test]
fn camera_lighting_and_mesh_changes_remain_independent() {
    let current = scene();
    let mut camera = current.clone();
    camera.camera.as_mut().unwrap().position[2] = 8.0;
    assert_eq!(
        current.changes_to(&camera),
        CanvasSceneChanges {
            camera: true,
            ..Default::default()
        }
    );

    let mut lighting = current.clone();
    lighting.lights[0].intensity *= 2.0;
    assert_eq!(
        current.changes_to(&lighting),
        CanvasSceneChanges {
            lighting: true,
            ..Default::default()
        }
    );

    let mut mesh = current.clone();
    mesh.objects[0].selected = true;
    assert_eq!(
        current.changes_to(&mesh),
        CanvasSceneChanges {
            mesh: true,
            ..Default::default()
        }
    );
}
