//! 后台receipt不能减入本次前台时钟；同步来源仍保留独立分页域。
use super::{FullSceneCpuTimings, SceneCpuPreparationDiagnostics};
use crate::production::{SceneCpuPreparationOrigin, SceneCpuWorkerReceipt};

#[test]
fn accepted_worker_cost_and_allocation_remain_separate_from_main_full_total() {
    let receipt = SceneCpuWorkerReceipt {
        allocation_id: 71,
        total_cpu_ns: 9_400_000_000,
        geometry_cpu_ns: 9_200_000_000,
        geometry_paging_cpu_ns: 4_000_000_000,
    };
    let mut timing = FullSceneCpuTimings {
        geometry_with_paging_ns: 30,
        geometry_checkpoints: None,
        bounds_visibility_ns: 20,
        material_normals_ns: 10,
        plan_ns: 65,
        preflight: Default::default(),
    };
    timing.preflight.with_worker_receipt(receipt);
    let mut target = SceneCpuPreparationDiagnostics::default();
    timing.record(&mut target, 90, 15, 0);
    assert_eq!(
        target.scene_cpu_preparation_origin,
        SceneCpuPreparationOrigin::Worker
    );
    assert_eq!(target.scene_cpu_worker_receipt, Some(receipt));
    assert_eq!(target.scene_cpu_worker_domain_overrun_ns, 0);
    assert_eq!(target.geometry_paging_cpu_ns, 0);
    assert_eq!(target.full_geometry_batch_plan_cpu_ns, 30);
    assert_eq!(target.full_scene_other_cpu_ns, 15);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
    // 同步来源仍真实扣同一次builder分页，不借之前后台结果或租约ID。
    timing.preflight.worker = None;
    timing.record(&mut target, 90, 15, 12);
    assert_eq!(
        target.scene_cpu_preparation_origin,
        SceneCpuPreparationOrigin::Inline
    );
    assert_eq!(target.scene_cpu_worker_receipt, None);
    assert_eq!(target.geometry_paging_cpu_ns, 12);
    assert_eq!(target.full_geometry_batch_plan_cpu_ns, 18);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
}

#[test]
fn malformed_worker_timer_is_visible_without_polluting_main_integer_account() {
    let mut timing = FullSceneCpuTimings {
        geometry_with_paging_ns: 30,
        geometry_checkpoints: None,
        bounds_visibility_ns: 20,
        material_normals_ns: 10,
        plan_ns: 65,
        preflight: Default::default(),
    };
    timing.preflight.with_worker_receipt(SceneCpuWorkerReceipt {
        allocation_id: 2,
        total_cpu_ns: 5,
        geometry_cpu_ns: 7,
        geometry_paging_cpu_ns: 10,
    });
    let mut target = SceneCpuPreparationDiagnostics::default();
    timing.record(&mut target, 90, 15, 0);
    assert_eq!(target.scene_cpu_worker_domain_overrun_ns, 3);
    assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
    assert_eq!(target.full_scene_other_cpu_ns, 15);
}
