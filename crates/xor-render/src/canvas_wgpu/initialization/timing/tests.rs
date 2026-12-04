//! 原单次探针的关闭/单次执行/互斥叶合同；不以合成时间作为GPU或性能证据。
use super::*;
use std::cell::Cell;

fn probe(enabled: bool) -> CreationTiming {
    CreationTiming {
        started: enabled.then(Instant::now),
        source: serde_json::json!({"fixture":"original_probe_protocol_only"}),
        samples: Vec::new(),
        pipeline_samples: None,
        pipeline_branches: None,
        constructor_details: None,
    }
}

#[test]
fn disabled_pipeline_probe_executes_once_without_allocating_samples_or_report() {
    let mut timing = probe(false);
    let calls = Cell::new(0);
    let value = CreationTiming::pipeline(Some(&mut timing), "cpu_source", "source", || {
        calls.set(calls.get() + 1);
        17
    });
    assert_eq!(value, 17);
    assert_eq!(calls.get(), 1);
    assert!(timing.pipeline_samples.is_none());
    CreationTiming::pipeline_branches(Some(&mut timing), true, true, true);
    assert!(timing.pipeline_branches.is_none());
    assert!(timing.samples.is_empty());
    assert!(timing.report(true).is_none());
}

#[test]
fn absent_reference_probe_preserves_original_result_and_one_execution() {
    let calls = Cell::new(0);
    let result = CreationTiming::pipeline(None, "raster_factory", "reference", || {
        calls.set(calls.get() + 1);
        Err::<u8, _>("原失败")
    });
    assert_eq!(result, Err("原失败"));
    assert_eq!(calls.get(), 1);
}

#[test]
fn enabled_disjoint_leaves_stay_inside_original_outer_phase_and_single_record() {
    let mut timing = probe(true);
    let outer = timing.start();
    let value = CreationTiming::pipeline(Some(&mut timing), "cpu_source", "source", || 4);
    let other = CreationTiming::pipeline(Some(&mut timing), "layout_factory", "layout", || 5);
    timing.record("scene_pipelines", outer);
    CreationTiming::pipeline_branches(Some(&mut timing), false, true, false);
    assert_eq!((value, other), (4, 5));
    let record = timing.report(true).unwrap();
    assert_eq!(record["schema"], "xor-renderer-initialization/1");
    assert_eq!(record["domain"], "CanvasRendererInit");
    assert_eq!(record["success"], true);
    assert_eq!(record["phases"].as_array().unwrap().len(), 1);
    let details = &record["pipeline_breakdown"];
    // 当前/3明示Direct与Visible基础Surface延后；顶层版本、原单次执行与互斥叶合同保持。
    assert_eq!(details["schema"], "xor-scene-pipeline-stages/3");
    assert_eq!(
        details["branches"],
        serde_json::json!({"legacy":false,"visible":true,"visible_surface_deferred":true,"direct_surface_deferred":true,"shadow_cascades":false})
    );
    let samples = details["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 2);
    assert_eq!(samples[0]["name"], "source");
    assert_eq!(samples[1]["name"], "layout");
    assert_eq!(samples[0]["kind"], "cpu_source");
    assert_eq!(samples[1]["kind"], "layout_factory");
    let total = samples
        .iter()
        .map(|sample| sample["wall_ms"].as_f64().unwrap())
        .sum::<f64>();
    assert!(
        samples
            .iter()
            .all(|sample| sample["wall_ms"].as_f64().unwrap().is_finite())
    );
    assert!(record["phases"][0]["wall_ms"].as_f64().unwrap() >= total);
}

#[test]
fn separate_constructors_never_share_pipeline_samples_or_failure_status() {
    let mut first = probe(true);
    let mut second = probe(true);
    CreationTiming::pipeline(Some(&mut first), "shader_module_api", "first_module", || ());
    CreationTiming::pipeline(Some(&mut second), "raster_factory", "second_raster", || ());
    let one = first.report(false).unwrap();
    let two = second.report(true).unwrap();
    assert_eq!(one["success"], false);
    assert_eq!(two["success"], true);
    assert_eq!(
        one["pipeline_breakdown"]["samples"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        two["pipeline_breakdown"]["samples"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        one["pipeline_breakdown"]["samples"][0]["name"],
        "first_module"
    );
    assert_eq!(
        two["pipeline_breakdown"]["samples"][0]["name"],
        "second_raster"
    );
}

#[test]
fn unexecuted_optional_branch_does_not_emit_a_fake_zero_stage() {
    let mut timing = probe(true);
    let enabled = false;
    if enabled {
        CreationTiming::pipeline(Some(&mut timing), "raster_factory", "not_executed", || ());
    }
    assert!(timing.pipeline_samples.is_none());
    assert!(
        timing
            .report(true)
            .unwrap()
            .get("pipeline_breakdown")
            .is_none()
    );
}

#[test]
fn constructor_probe_disabled_and_none_preserve_results_without_details() {
    let mut timing = probe(false);
    let calls = Cell::new(0);
    for sample in [Some(&mut timing), None] {
        let value = CreationTiming::factory(
            sample,
            "visibility",
            "linear",
            "compute_factory",
            "cull",
            || {
                calls.set(calls.get() + 1);
                Err::<(), _>("原拒绝")
            },
        );
        assert_eq!(value, Err("原拒绝"));
    }
    CreationTiming::factory_branch(Some(&mut timing), "visibility", false);
    assert_eq!(calls.get(), 2);
    assert!(timing.constructor_details.is_none());
    assert!(timing.report(true).is_none());
}

#[test]
fn constructor_nested_borrow_uses_one_owner_and_never_fabricates_submission() {
    let mut timing = probe(true);
    let value = timing.measure("visibility", |probe| {
        CreationTiming::factory(
            Some(probe),
            "visibility",
            "linear",
            "compute_factory",
            "cull",
            || 19,
        )
    });
    CreationTiming::factory_branch(Some(&mut timing), "hierarchy", false);
    let report = timing.report(false).unwrap();
    assert_eq!(value, 19);
    assert_eq!(report["success"], false);
    let detail = &report["constructor_breakdown"];
    assert_eq!(detail["samples"].as_array().unwrap().len(), 1);
    assert_eq!(detail["samples"][0]["owner"], "linear");
    assert_eq!(detail["branches"][0]["enabled"], false);
    assert!(detail["submission"]["constructor_submit_wall_ms"].is_null());
    assert!(detail["submission"]["constructor_gpu_completion_ms"].is_null());
    let child = detail["samples"][0]["wall_ms"].as_f64().unwrap();
    assert!(report["phases"][0]["wall_ms"].as_f64().unwrap() >= child);
}
