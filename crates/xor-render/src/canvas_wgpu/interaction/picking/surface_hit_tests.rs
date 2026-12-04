//! 原全扫差分、真实访问计数与场景寿命；不把局部复用签成BVH/性能达标。
use super::super::front_surface_target;
use super::*;
use crate::canvas_scene::CanvasInputOutcome;
mod fixture;
mod measurement;
mod oracle;

fn compare(old: &CanvasInputOutcome, new: &CanvasInputOutcome) {
    assert_eq!(new.picked_object_id, old.picked_object_id);
    assert_eq!(
        new.pointer_surface_blocked_reason,
        old.pointer_surface_blocked_reason
    );
    assert_eq!(new.selection_ray, old.selection_ray);
    assert_eq!(new.selection_requested, old.selection_requested);
    assert_eq!(
        new.picked_world_position
            .map(|point| point.map(f32::to_bits)),
        old.picked_world_position
            .map(|point| point.map(f32::to_bits)),
        "最近world必须保原完整f32位身份"
    );
}

#[test]
fn front_surface_reuse_matches_original_full_scan_for_shared_independent_and_nonuniform_trs() {
    for count in [1, 100, 1000] {
        for shared in [false, true] {
            for transformed in [false, true] {
                let scene = fixture::scene(count, shared, transformed);
                for perspective in [false, true] {
                    let camera = fixture::camera(perspective);
                    for point in [[0.5, 0.5], [0.48, 0.52], [0., 0.]] {
                        let old = oracle::legacy(camera, &scene, point, 1.);
                        let new = front_surface_target(camera, &scene, point, 1.);
                        compare(&old, &new);
                        if !transformed && point == [0.5, 0.5] {
                            assert_eq!(new.picked_object_id.as_deref(), Some("surface-0000"));
                            let point = new.picked_world_position.unwrap();
                            assert!(point[0].abs() < 1e-5 && point[1].abs() < 1e-5);
                            assert!((point[2] - 2.).abs() < 1e-5);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn front_surface_reuse_keeps_tie_readonly_hidden_mask_and_first_unsupported_priority() {
    let camera = fixture::camera(false);
    let mut scene = fixture::scene(2, true, false);
    scene.objects[0].id = "z-tie".into();
    scene.objects[1] = scene.objects[0].clone();
    scene.objects[1].id = "a-tie".into();
    scene.objects[1].selectable = false;
    for reversed in [false, true] {
        if reversed {
            scene.objects.reverse();
        }
        let old = oracle::legacy(camera, &scene, [0.5; 2], 1.);
        let new = front_surface_target(camera, &scene, [0.5; 2], 1.);
        compare(&old, &new);
        assert_eq!(new.picked_object_id.as_deref(), Some("a-tie"));
        assert_eq!(
            new.pointer_surface_blocked_reason.as_deref(),
            Some("最近可见Surface不可编辑，禁止穿过前景")
        );
    }
    let mut unknown = CanvasSceneObject::new("unknown-first", CanvasSceneShape::Cube);
    unknown.mesh_asset = Some("no-pick-surface".into());
    scene.objects.insert(0, unknown);
    scene.objects.push(scene.objects[0].clone());
    scene.objects.last_mut().unwrap().id = "unknown-last".into();
    let new = front_surface_target(camera, &scene, [0.5; 2], 1.);
    compare(&oracle::legacy(camera, &scene, [0.5; 2], 1.), &new);
    assert_eq!(new.picked_object_id.as_deref(), Some("unknown-first"));
    assert!(new.picked_world_position.is_none());
    scene.objects[0].visible = false;
    let new = front_surface_target(camera, &scene, [0.5; 2], 1.);
    compare(&oracle::legacy(camera, &scene, [0.5; 2], 1.), &new);
    assert_eq!(new.picked_object_id.as_deref(), Some("unknown-last"));
    scene.objects.last_mut().unwrap().layers = crate::canvas_scene::CanvasLayerMask::from_bits(0);
    let new = front_surface_target(camera, &scene, [0.5; 2], 1.);
    compare(&oracle::legacy(camera, &scene, [0.5; 2], 1.), &new);
    assert_eq!(new.picked_object_id.as_deref(), Some("a-tie"));
}

#[test]
fn front_surface_reuse_visits_winning_mesh_triangles_once_and_does_not_cache_old_scene() {
    let camera = fixture::camera(false);
    let mut scene = fixture::scene(100, true, false);
    work::reset();
    let old = oracle::legacy(camera, &scene, [0.5; 2], 1.);
    let old_work = work::snapshot();
    let strong = std::sync::Arc::strong_count(&scene.objects[0].pick_triangles);
    work::reset();
    let new = front_surface_target(camera, &scene, [0.5; 2], 1.);
    let new_work = work::snapshot();
    compare(&old, &new);
    assert_eq!(old_work.coverage_objects, 100);
    assert_eq!(new_work.coverage_objects, old_work.coverage_objects);
    assert_eq!(new_work.surface_objects, old_work.surface_objects);
    assert_eq!(old_work.triangles, 101 * 64);
    assert_eq!(new_work.triangles, 100 * 64);
    assert_eq!(
        std::sync::Arc::strong_count(&scene.objects[0].pick_triangles),
        strong
    );
    let previous = scene.objects[0].pick_triangles.clone();
    scene.objects[0].pick_triangles = std::sync::Arc::new((*previous).clone());
    assert!(!std::sync::Arc::ptr_eq(
        &previous,
        &scene.objects[0].pick_triangles
    ));
    scene.objects[0].position[2] = 4.;
    let moved = front_surface_target(camera, &scene, [0.5; 2], 1.);
    compare(&oracle::legacy(camera, &scene, [0.5; 2], 1.), &moved);
    assert!((moved.picked_world_position.unwrap()[2] - 4.).abs() < 1e-5);
    scene.objects[0].visible = false;
    let hidden = front_surface_target(camera, &scene, [0.5; 2], 1.);
    compare(&oracle::legacy(camera, &scene, [0.5; 2], 1.), &hidden);
    assert!(hidden.picked_object_id.is_none());
}
