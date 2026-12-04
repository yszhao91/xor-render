//! 测量整个FrontSurface入口而非仅三角循环；原CAD完整输入另沿B真实项目测量。
use super::*;
use serde_json::json;
use web_time::Instant;

fn sample(camera: OrbitCamera, scene: &CanvasSceneSnapshot, legacy: bool) -> serde_json::Value {
    work::reset();
    let started = Instant::now();
    let outcome = if legacy {
        oracle::legacy(camera, scene, [0.5; 2], 1.)
    } else {
        front_surface_target(camera, scene, [0.5; 2], 1.)
    };
    let elapsed = u64::try_from(started.elapsed().as_nanos()).unwrap();
    let work = work::snapshot();
    json!({"elapsed_ns":elapsed,"objects_coverage":work.coverage_objects,
        "objects_narrow":work.surface_objects,"triangle_tests":work.triangles,
        "id":outcome.picked_object_id,
        "world_bits":outcome.picked_world_position.map(|p|p.map(f32::to_bits)),
        "blocked":outcome.pointer_surface_blocked_reason})
}

#[test]
#[ignore = "真实CPU测量窗口独占；只FrontSurface入口，非App/GPU/FPS，单线程"]
fn front_surface_hit_reuse_cpu_samples_original_full_scan_at_100_1000_shared_independent_trs() {
    for count in [100, 1000] {
        for shared in [false, true] {
            for transformed in [false, true] {
                let camera = fixture::camera(true);
                let mut cold = Vec::new();
                for at in 0..16 {
                    let build_started = Instant::now();
                    let scene = fixture::scene(count, shared, transformed);
                    let build_ns = u64::try_from(build_started.elapsed().as_nanos()).unwrap();
                    let (old, new) = if at % 2 == 0 {
                        (sample(camera, &scene, true), sample(camera, &scene, false))
                    } else {
                        let new = sample(camera, &scene, false);
                        (sample(camera, &scene, true), new)
                    };
                    for field in ["id", "world_bits", "blocked"] {
                        assert_eq!(old[field], new[field]);
                    }
                    cold.push(json!({"snapshot_construct_ns":build_ns,
                        "legacy_first":at%2==0,"legacy":old,"reuse":new}));
                }
                let mut scene = fixture::scene(count, shared, transformed);
                let mut samples = Vec::new();
                for block in 0..4 {
                    for legacy in [true, false, false, true] {
                        for _ in 0..8 {
                            samples.push(json!({"block":block,"legacy":legacy,
                                "sample":sample(camera,&scene,legacy)}));
                        }
                    }
                }
                let update_started = Instant::now();
                scene.objects[0].position[2] = 3.;
                let update_ns = u64::try_from(update_started.elapsed().as_nanos()).unwrap();
                let old = oracle::legacy(camera, &scene, [0.5; 2], 1.);
                let new = front_surface_target(camera, &scene, [0.5; 2], 1.);
                compare(&old, &new);
                assert!(new.picked_object_id.is_some());
                eprintln!(
                    "XOR_FRONT_SURFACE_REUSE_CPU {}",
                    json!({
                    "instances":count,"shared":shared,"transformed":transformed,
                    "cold_snapshots":16,"cold_is_os_cold":false,
                    "processes":1,"warm_samples_per_side":64,
                    "instrumentation":"cfg(test) per-object/per-triangle Cell counters, same on both sides",
                    "cold":cold,"warm":samples,"update_ns":update_ns,
                    "after_update":{"legacy":sample(camera,&scene,true),"reuse":sample(camera,&scene,false)},
                    "scope":"complete Renderer FrontSurface query only; not full CAD input, GPU or FPS",
                    "remaining":"object/triangle first sweep unchanged; no BVH installed"})
                );
            }
        }
    }
}
