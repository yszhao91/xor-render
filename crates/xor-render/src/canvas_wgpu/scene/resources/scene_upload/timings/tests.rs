//! 分域计时投影的包含关系；真实Native首帧/Delta仍由原成功帧诊断验收。
use super::{FullSceneCpuTimings, SceneCpuPreparationDiagnostics};

fn receipt() -> FullSceneCpuTimings {
    FullSceneCpuTimings {
        geometry_with_paging_ns: 30,
        geometry_checkpoints: None,
        bounds_visibility_ns: 20,
        material_normals_ns: 10,
        plan_ns: 65,
        preflight: Default::default(),
    }
}

fn sum(target: &SceneCpuPreparationDiagnostics) -> u64 {
    target.full_geometry_batch_plan_cpu_ns
        + target.geometry_paging_cpu_ns
        + target.full_bounds_visibility_plan_cpu_ns
        + target.full_material_normals_plan_cpu_ns
        + target.full_scene_commit_cpu_ns
        + target.full_scene_other_cpu_ns
        + target.full_asset_validation_plan_cpu_ns
        + target.full_asset_texture_plan_cpu_ns
        + target.full_asset_directory_plan_cpu_ns
        + target.full_lightmap_receiver_plan_cpu_ns
        + target.full_lightmap_texture_plan_cpu_ns
        + target.full_identity_scope_cpu_ns
}

#[test]
fn full_domains_account_paging_once_and_preserve_parent_total() {
    let mut target = SceneCpuPreparationDiagnostics::default();
    receipt().record(&mut target, 90, 15, 12);
    assert!(target.full_scene_domains_recorded);
    assert_eq!(target.full_geometry_batch_plan_cpu_ns, 18);
    assert_eq!(target.full_scene_other_cpu_ns, 15);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
    assert_eq!(sum(&target), 90);
}

#[test]
fn recovery_full_domains_include_same_completed_plan_and_commit() {
    let timings = receipt();
    let mut target = SceneCpuPreparationDiagnostics::default();
    let commit = 15;
    timings.record(&mut target, timings.recovery_total_ns(commit), commit, 12);
    assert_eq!(sum(&target), 80);
    assert_eq!(target.full_scene_other_cpu_ns, 5);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
}

#[test]
fn full_preflight_receipt_is_disjoint_and_recovery_counts_same_source_work() {
    let timings = FullSceneCpuTimings {
        preflight: super::super::FullScenePreflightTimings {
            asset_validation_ns: 3,
            asset_textures_ns: 7,
            asset_directory_ns: 5,
            lightmap_receivers_ns: 2,
            lightmap_textures_ns: 4,
            identity_scope_ns: 1,
            worker: None,
        },
        ..receipt()
    };
    let mut target = SceneCpuPreparationDiagnostics::default();
    timings.record(&mut target, 120, 15, 12);
    assert_eq!(sum(&target), 120);
    assert_eq!(target.full_asset_texture_plan_cpu_ns, 7);
    assert_eq!(target.full_scene_other_cpu_ns, 23);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
    let recovered = timings.recovery_total_ns(15);
    timings.record(&mut target, recovered, 15, 12);
    assert_eq!(recovered, 102);
    assert_eq!(sum(&target), recovered);
    assert_eq!(target.full_scene_other_cpu_ns, 5);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
}

#[test]
fn invalid_nested_timer_or_overflow_is_explicit_instead_of_silent_zero() {
    let mut target = SceneCpuPreparationDiagnostics::default();
    receipt().record(&mut target, 100, 15, 31);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 1);
    receipt().record(&mut target, 50, 15, 12);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 25);
    let huge = FullSceneCpuTimings {
        geometry_with_paging_ns: u64::MAX,
        ..receipt()
    };
    huge.record(&mut target, u64::MAX, 15, 0);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, u64::MAX);
}
