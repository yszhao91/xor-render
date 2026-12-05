//! 共用框选定位合同及同源前后CPU测量，夹具不冒充BIM/装配业务。
use super::*;
use crate::{
    canvas_scene::CanvasSceneShape,
    production::{RenderMeshAsset, RenderMeshVertex},
};
use std::sync::Arc;
use web_time::Instant;

fn repeated_scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (vertices, indices) = crate::MeshBuilder::sphere(1.0, 256, 128);
    let vertices = vertices
        .into_iter()
        .map(|v| RenderMeshVertex {
            position: v.position,
            normal: v.normal,
            uv: v.uv,
            tangent: [1., 0., 0., 1.],
        })
        .collect::<Vec<_>>();
    let mesh = RenderMeshAsset {
        key: "shared-part".into(),
        revision: 1,
        vertices: vertices.into(),
        indices: indices.into(),
        uv1: None,
        submeshes: vec![],
        animation: None,
    };
    let objects = (0..96)
        .map(|i| {
            let mut object = CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
            object.mesh_asset = Some(mesh.key.clone());
            object.position = [(i % 12) as f32 * 3., (i / 12) as f32 * 3., 0.];
            object.scale = [-1.0, 1.2, 0.7];
            object.rotation_degrees = [17., 31., -24.];
            object
        })
        .collect();
    (
        CanvasSceneSnapshot {
            objects,
            ..Default::default()
        },
        RenderAssetSnapshot {
            meshes: vec![mesh],
            ..Default::default()
        },
    )
}

/// 开发测量显式运行；不把运行时长阈值或GPU利用率当作性能合同。
#[test]
#[ignore = "CPU测量：同一sphere网格96实例的完整框选定位，比较相同dev配置前后中位数"]
fn repeated_mesh_focus_measurement() {
    let (scene, assets) = repeated_scene();
    let mut values = Vec::new();
    let mut result = None;
    for _ in 0..7 {
        let start = Instant::now();
        result = std::hint::black_box(focus_bounds(
            &scene,
            &assets,
            None,
            crate::canvas_scene::CanvasLayerMask::ALL,
        ));
        values.push(start.elapsed().as_secs_f64() * 1000.);
    }
    assert!(result.is_some());
    values.sort_by(f64::total_cmp);
    println!(
        "FOCUS_MEASURE {}",
        serde_json::json!({"instances":scene.objects.len(),"vertices":assets.meshes[0].vertices.len(),"samples_ms":values,"median_ms":values[3],"bounds":result.map(|(c,r)|([c.x,c.y,c.z],r))})
    );
}

#[test]
fn repeated_imported_geometry_fits_actual_vertices_across_views() {
    let (scene, assets) = repeated_scene();
    for aspect in [850. / 200., 200. / 850., 1.] {
        let mut camera = OrbitCamera::default();
        assert!(focus_with_mask_fitted(
            &mut camera,
            &scene,
            &assets,
            None,
            crate::canvas_scene::CanvasLayerMask::ALL,
            aspect
        ));
        let vp = camera.view_projection(aspect);
        for object in &scene.objects {
            let transform = object_transform(object);
            for v in assets.meshes[0].vertices.iter() {
                let p = transform_point(transform, v.position);
                let clip = vp * rcmg_game::Vec4::new(p.x, p.y, p.z, 1.);
                assert!(clip.w > 0.);
                let p = clip.truncate() / clip.w;
                assert!(
                    p.x.abs() <= 1. && p.y.abs() <= 1. && (0.0..=1.0).contains(&p.z),
                    "{p:?}"
                );
            }
        }
    }
}

#[test]
fn changed_payload_and_transform_are_seen_on_next_focus() {
    let (mut scene, mut assets) = repeated_scene();
    let before = focus_bounds(
        &scene,
        &assets,
        Some(&["part-0".into()]),
        crate::canvas_scene::CanvasLayerMask::ALL,
    )
    .unwrap();
    let mut vertices = assets.meshes[0].vertices.to_vec();
    for vertex in &mut vertices {
        for p in &mut vertex.position {
            *p *= 10.;
        }
    }
    assets.meshes[0].vertices = Arc::from(vertices);
    scene.objects[0].position[0] += 100.;
    let after = focus_bounds(
        &scene,
        &assets,
        Some(&["part-0".into()]),
        crate::canvas_scene::CanvasLayerMask::ALL,
    )
    .unwrap();
    assert!(after.1 > before.1 * 5.);
    assert!((after.0.x - before.0.x - 100.).abs() < 0.001);
}
