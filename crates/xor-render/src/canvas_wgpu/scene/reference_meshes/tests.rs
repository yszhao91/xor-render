//! 真实源资产参考查询；不把静态CPU命中当作GPU可见性验收。
use super::*;
use crate::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    canvas_wgpu::{camera::OrbitCamera, interaction::front_surface_target_with_reference},
    production::{RenderMeshVertex, RenderPrimitiveBinding, RenderSubmesh},
};
use std::sync::{atomic::AtomicBool, Arc};
mod budget;
mod support;
mod unsupported;
use support::*;

#[test]
fn installed_readonly_mesh_occludes_back_surface_without_changing_selection_rights() {
    let sources = sources(1);
    let mut front = object("tile");
    front.position[2] = 4.;
    front.selectable = false;
    let back = CanvasSceneObject::new("back", CanvasSceneShape::Sphere);
    let scene = CanvasSceneSnapshot {
        objects: vec![back, front],
        ..Default::default()
    };
    let prepared = prepare(&scene, &sources, u64::MAX, None).unwrap();
    let query = query(&prepared, &sources);
    for readonly in [false, true] {
        let hit = front_surface_target_with_reference(
            camera(50.),
            &scene,
            [0.5, 0.5],
            1.,
            None,
            readonly,
            Some(query),
        )
        .0;
        assert_eq!(hit.picked_object_id.as_deref(), Some("tile"));
        assert_eq!(hit.picked_world_position, Some([0., 0., 4.]));
        assert_eq!(hit.pointer_surface_blocked_reason.is_some(), !readonly);
        assert!(!hit.selection_requested);
    }
    assert!(!scene.objects[1].selectable);
}

#[test]
fn same_revision_different_payload_missing_and_unsupported_sources_are_blocked() {
    let mut sources = sources(1);
    let scene = CanvasSceneSnapshot {
        objects: vec![object("tile")],
        ..Default::default()
    };
    let prepared = prepare(&scene, &sources, u64::MAX, None).unwrap();
    let original = sources["mesh"].clone();
    for changed in [
        RenderMeshAsset {
            revision: 2,
            ..original.clone()
        },
        RenderMeshAsset {
            vertices: original.vertices.to_vec().into(),
            ..original.clone()
        },
        RenderMeshAsset {
            indices: original.indices.to_vec().into(),
            ..original.clone()
        },
    ] {
        sources.insert("mesh".into(), changed);
        let result = front_surface_target_with_reference(
            camera(50.),
            &scene,
            [0.5, 0.5],
            1.,
            None,
            true,
            Some(query(&prepared, &sources)),
        )
        .0;
        assert!(result.pointer_surface_blocked_reason.is_some());
        assert!(result.picked_world_position.is_none());
    }
    sources.clear();
    assert!(query(&prepared, &sources).mesh("mesh").is_none());
    let mut line = original;
    line.indices = Arc::from([]);
    line.submeshes[0].primitive = RenderPrimitiveBinding::AuthoredLinesNative;
    line.submeshes[0].index_count = 0;
    line.submeshes[0].edge_indices = Some(vec![0, 1].into());
    sources.insert("mesh".into(), line);
    let lines = prepare(&scene, &sources, u64::MAX, None).unwrap();
    let result = front_surface_target_with_reference(
        camera(50.),
        &scene,
        [0.5, 0.5],
        1.,
        None,
        true,
        Some(query(&lines, &sources)),
    )
    .0;
    assert!(result.pointer_surface_blocked_reason.is_some());
}

#[test]
fn asset_reference_respects_near_far_layers_and_mirrored_nonuniform_trs() {
    let sources = sources(1);
    for scale in [[1., 1., 1.], [-2., 3., 0.25], [1., 1., 2_f32.powi(28)]] {
        let mut mesh = object("tile");
        mesh.scale = scale;
        mesh.rotation_degrees = [0., 0., 37.];
        let mut scene = CanvasSceneSnapshot {
            objects: vec![mesh],
            ..Default::default()
        };
        let prepared = prepare(&scene, &sources, u64::MAX, None).unwrap();
        for (z, far, hit) in [(4., 50., true), (-10., 15., false), (9.75, 50., false)] {
            scene.objects[0].position[2] = z;
            let result = front_surface_target_with_reference(
                camera(far),
                &scene,
                [0.5, 0.5],
                1.,
                None,
                true,
                Some(query(&prepared, &sources)),
            )
            .0;
            assert_eq!(
                result.picked_world_position.is_some(),
                hit,
                "scale={scale:?}, z={z}"
            );
            if hit {
                assert!((result.picked_world_position.unwrap()[2] - z).abs() < 1.0e-5);
            }
        }
        scene.objects[0].visible = false;
        assert!(front_surface_target_with_reference(
            camera(50.),
            &scene,
            [0.5, 0.5],
            1.,
            None,
            true,
            Some(query(&prepared, &sources))
        )
        .0
        .picked_object_id
        .is_none());
    }
}

#[test]
fn shared_source_build_is_unique_bounded_cancellable_and_keeps_original_arcs() {
    let sources = sources(4096);
    let scene = CanvasSceneSnapshot {
        objects: vec![object("a"), object("b")],
        ..Default::default()
    };
    let prepared = prepare(&scene, &sources, u64::MAX, None).unwrap();
    assert_eq!(prepared.entries.len(), 1);
    let mesh = query(&prepared, &sources).mesh("mesh").unwrap();
    assert!(Arc::ptr_eq(
        &mesh.source.vertices,
        &sources["mesh"].vertices
    ));
    assert!(Arc::ptr_eq(&mesh.source.indices, &sources["mesh"].indices));
    let candidates = mesh
        .candidates(rcmg_game::Vec3::new(4096., 0., 10.), rcmg_game::Vec3::NEG_Z)
        .unwrap();
    assert!(candidates.contains(&2048));
    assert!(
        candidates.len() <= 16,
        "粗BVH候选仍只精筛少量原三角形，而非4096条全扫"
    );
    assert!(prepare(&scene, &sources, prepared.capacity_bytes() - 1, None).is_err());
    assert!(prepare(&scene, &sources, u64::MAX, Some(&AtomicBool::new(true))).is_err());
    // 失败的候选没有修改旧索引；旧源与旧索引仍可查询。
    assert!(query(&prepared, &sources).mesh("mesh").is_some());
}

#[test]
fn bvh_candidates_preserve_independent_full_triangle_oracle() {
    use rcmg_game::{DVec3, Vec3};
    use rcmg_geometry::ray_query::{ray_triangle, Ray3};
    let sources = sources(1024);
    let scene = CanvasSceneSnapshot {
        objects: vec![object("tile")],
        ..Default::default()
    };
    let prepared = prepare(&scene, &sources, u64::MAX, None).unwrap();
    let mesh = query(&prepared, &sources).mesh("mesh").unwrap();
    let source = &sources["mesh"];
    let convert = |p: Vec3| DVec3::new(p.x as f64, p.y as f64, p.z as f64);
    for x in [-2., 0., 0.8, 1., 20., 1000., 2046., 2050.] {
        for direction in [Vec3::NEG_Z, Vec3::new(0., 0., -1.0e-12), Vec3::Z] {
            let origin = Vec3::new(x, -0.5, 10.);
            let ray = Ray3::new(convert(origin), convert(direction)).unwrap();
            let hit = |slot: usize| {
                let points = std::array::from_fn::<_, 3, _>(|j| {
                    convert(position(
                        &source.vertices[source.indices[slot * 3 + j] as usize],
                    ))
                });
                ray_triangle(&ray, points[0], points[1], points[2])
                    .unwrap()
                    .is_some()
            };
            let expected = (0..source.indices.len() / 3)
                .filter(|&slot| hit(slot))
                .collect::<Vec<_>>();
            let candidates = mesh.candidates(origin, direction).unwrap();
            assert!(candidates.len() <= 32);
            let actual = candidates
                .into_iter()
                .filter(|&slot| hit(slot))
                .collect::<Vec<_>>();
            assert_eq!(actual, expected, "x={x}, direction={direction:?}");
        }
    }
}
