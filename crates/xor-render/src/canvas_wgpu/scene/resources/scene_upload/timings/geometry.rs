//! 原Full几何时钟的可选边界投影；只持局部整数，不拥有资源或第二计时账本。
use crate::production::FullGeometryPreparationDiagnostics;
use web_time::Instant;

pub(in crate::canvas_wgpu::scene::resources::scene_upload) fn checkpoint(
    boundaries: &mut Option<[u64; 3]>,
    index: usize,
    started: Instant,
) {
    checkpoint_with(boundaries, index, || {
        crate::canvas_wgpu::scene::elapsed_ns(started)
    });
}
fn checkpoint_with(
    boundaries: &mut Option<[u64; 3]>,
    index: usize,
    read_elapsed: impl FnOnce() -> u64,
) {
    if let Some(boundaries) = boundaries {
        boundaries[index] = read_elapsed();
    }
}

pub(super) fn project(
    [dispatch, built, validated]: [u64; 3],
    total: u64,
    paging: u64,
    worker: bool,
) -> FullGeometryPreparationDiagnostics {
    let order_overrun = dispatch
        .saturating_sub(built)
        .max(built.saturating_sub(validated))
        .max(validated.saturating_sub(total));
    let build = built.saturating_sub(dispatch);
    let paging_overrun = if worker {
        paging
    } else {
        paging.saturating_sub(build)
    };
    let overrun = order_overrun.max(paging_overrun);
    if overrun != 0 {
        return FullGeometryPreparationDiagnostics {
            domain_overrun_cpu_ns: overrun,
            ..Default::default()
        };
    }
    FullGeometryPreparationDiagnostics {
        seed_validate_dispatch_cpu_ns: if worker { built } else { dispatch },
        build_scene_excluding_paging_cpu_ns: (!worker).then_some(build - paging),
        author_indirect_validate_cpu_ns: validated - built,
        geometry_pages_plan_cpu_ns: total - validated,
        domain_overrun_cpu_ns: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_wgpu::scene::resources::scene_upload::FullSceneCpuTimings;
    use crate::production::{SceneCpuPreparationDiagnostics, SceneCpuWorkerReceipt};

    fn timings(boundaries: Option<[u64; 3]>) -> FullSceneCpuTimings {
        FullSceneCpuTimings {
            geometry_with_paging_ns: 30,
            geometry_checkpoints: boundaries,
            bounds_visibility_ns: 20,
            material_normals_ns: 10,
            plan_ns: 65,
            preflight: Default::default(),
        }
    }
    fn sum(parts: FullGeometryPreparationDiagnostics) -> u64 {
        parts.seed_validate_dispatch_cpu_ns
            + parts.build_scene_excluding_paging_cpu_ns.unwrap_or(0)
            + parts.author_indirect_validate_cpu_ns
            + parts.geometry_pages_plan_cpu_ns
    }

    #[test]
    fn inline_geometry_parts_close_original_total_and_count_paging_once() {
        let mut original = SceneCpuPreparationDiagnostics::default();
        timings(None).record(&mut original, 90, 15, 5);
        let mut detailed = SceneCpuPreparationDiagnostics::default();
        timings(Some([3, 15, 24])).record(&mut detailed, 90, 15, 5);
        let parts = detailed.full_geometry_stages.take().unwrap();
        assert_eq!(parts.seed_validate_dispatch_cpu_ns, 3);
        assert_eq!(parts.build_scene_excluding_paging_cpu_ns, Some(7));
        assert_eq!(parts.author_indirect_validate_cpu_ns, 9);
        assert_eq!(parts.geometry_pages_plan_cpu_ns, 6);
        assert_eq!(parts.domain_overrun_cpu_ns, 0);
        assert_eq!(sum(parts), detailed.full_geometry_batch_plan_cpu_ns);
        assert_eq!(detailed.geometry_paging_cpu_ns, 5);
        assert_eq!(detailed, original, "细分不改任何原总计或来源字段");
        let extreme = project([1, u64::MAX - 3, u64::MAX - 1], u64::MAX, 5, false);
        assert_eq!(extreme.domain_overrun_cpu_ns, 0);
        assert_eq!(sum(extreme), u64::MAX - 5);
    }

    #[test]
    fn worker_has_no_inline_build_cost_and_keeps_worker_receipt_separate() {
        let mut timing = timings(Some([3, 5, 12]));
        let receipt = SceneCpuWorkerReceipt {
            allocation_id: 77,
            total_cpu_ns: 1000,
            geometry_cpu_ns: 800,
            geometry_paging_cpu_ns: 400,
        };
        timing.preflight.with_worker_receipt(receipt);
        let mut target = SceneCpuPreparationDiagnostics::default();
        timing.record(&mut target, 90, 15, 0);
        let parts = target.full_geometry_stages.unwrap();
        assert_eq!(parts.build_scene_excluding_paging_cpu_ns, None);
        assert_eq!(parts.seed_validate_dispatch_cpu_ns, 5);
        assert_eq!(sum(parts), 30);
        assert_eq!(target.full_geometry_batch_plan_cpu_ns, 30);
        assert_eq!(target.geometry_paging_cpu_ns, 0);
        assert_eq!(target.scene_cpu_worker_receipt, Some(receipt));
        let value = serde_json::to_value(target).unwrap();
        assert!(value["full_geometry_stages"]["build_scene_excluding_paging_cpu_ns"].is_null());
    }

    #[test]
    fn invalid_child_boundaries_are_visible_without_changing_original_total() {
        for (boundaries, paging, expected) in
            [([4, 3, 24], 0, 1), ([3, 4, 31], 0, 1), ([3, 4, 24], 2, 1)]
        {
            let mut target = SceneCpuPreparationDiagnostics::default();
            timings(Some(boundaries)).record(&mut target, 90, 15, paging);
            assert_eq!(
                target.full_geometry_stages.unwrap().domain_overrun_cpu_ns,
                expected
            );
            assert_eq!(target.full_geometry_batch_plan_cpu_ns, 30 - paging);
            assert_eq!(target.full_scene_domain_overrun_cpu_ns, 0);
        }
        assert_eq!(project([3, 5, 12], 30, 1, true).domain_overrun_cpu_ns, 1);
    }

    #[test]
    fn disabled_checkpoint_does_not_call_clock_and_historical_wire_shape_stays_absent() {
        let mut disabled = None;
        checkpoint_with(&mut disabled, usize::MAX, || {
            panic!("关闭时不得读取新增时钟")
        });
        let mut enabled = Some([0; 3]);
        checkpoint_with(&mut enabled, 1, || 19);
        assert_eq!(enabled, Some([0, 19, 0]));
        let old = SceneCpuPreparationDiagnostics::default();
        let value = serde_json::to_value(old).unwrap();
        assert!(value.get("full_geometry_stages").is_none());
        let decoded: SceneCpuPreparationDiagnostics = serde_json::from_value(value).unwrap();
        assert_eq!(decoded.full_geometry_stages, None);
    }
}
