//! 普通 reset 的空身份前置计划与最后取号，使用局部 Atomic 验证纯拒绝。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceBudget;
use crate::canvas_wgpu::scene::occlusion::{
    OcclusionPlanInputs, OcclusionProducer, OcclusionProducerError, OcclusionViewDesc,
    SeedInputCapacities,
};
use std::sync::atomic::{AtomicU32, Ordering};

fn admitted(counter: &AtomicU32) -> (CanvasSceneSnapshot, SceneMesh, SceneBounds, GpuScenePlan) {
    let (scene, mesh, bounds) = inputs();
    let mut plan =
        GpuScenePlan::plan_initial(&wgpu::Limits::default(), true, &scene, &mesh, &bounds).unwrap();
    plan.admit_scope_with(|slots| slots.admit_scope_from(counter))
        .unwrap();
    (scene, mesh, bounds, plan)
}

fn reset_plan(
    old: &GpuScenePlan,
    scene: &CanvasSceneSnapshot,
    mesh: &SceneMesh,
    bounds: &SceneBounds,
) -> GpuScenePlan {
    let mut base = from_rows(old);
    base.identities = PlanningBase::current_identities(&old.identities, true);
    base.plan(&wgpu::Limits::default(), scene, mesh, bounds)
        .unwrap()
}

fn future_inputs(plan: &GpuScenePlan) -> SeedInputCapacities {
    let [transforms, appearances, references, metadata, materials] =
        plan.planned_capacities([1 << 20; 5]);
    SeedInputCapacities {
        transforms,
        appearances,
        references,
        metadata,
        materials,
    }
}

#[test]
fn full_reset_plan_drop_and_downstream_resource_rejection_do_not_consume_scope() {
    let counter = AtomicU32::new(41);
    let (scene, mesh, bounds, old) = admitted(&counter);
    assert_eq!(old.identities.scope(), 41);
    assert_eq!(counter.load(Ordering::Relaxed), 42);
    let old_metadata = old.metadata.values.clone();
    let old_refs = old.references.values.clone();
    let (budget, _seed) = ResourceBudget::with_initial(263, 0);
    let producer = OcclusionProducer::new(budget.clone());
    let views = [OcclusionViewDesc {
        slot: 0,
        rect: [0, 0, 1, 1],
    }];
    let geometry: Vec<_> = mesh
        .geometry_pages
        .iter()
        .map(|page| crate::production::GeometryGraphPage {
            vertices: (std::mem::size_of_val(page.vertices.as_slice()) as u64).max(4),
            indices: (std::mem::size_of_val(page.indices.as_slice()) as u64).max(4),
        })
        .collect();
    for _ in 0..3 {
        let plan = reset_plan(&old, &scene, &mesh, &bounds);
        assert_eq!(plan.identities.scope(), 0);
        assert!(plan.references.values.iter().all(|row| row.scope == 0));
        assert!(plan.metadata.values.iter().all(|row| row.scope == 0));
        // 使用实际 M1 纯计划，以未来表容量做下游预算拒绝，不能只模拟 Err。
        let result = producer.plan(
            &wgpu::Limits::default(),
            wgpu::Features::empty(),
            OcclusionPlanInputs {
                enabled: true,
                display_style: crate::canvas_scene::CanvasDisplayStyle::Shaded,
                storage_instances: true,
                mesh_revision: 2,
                mesh: &mesh,
                capacities: future_inputs(&plan),
                geometry_capacities: &geometry,
                extent: [1, 1],
                views: &views,
            },
        );
        assert!(matches!(result, Err(OcclusionProducerError::Budget { .. })));
        drop(plan);
        assert_eq!(counter.load(Ordering::Relaxed), 42);
        assert_eq!(budget.used_bytes(), 0);
    }
    assert_eq!(old.metadata.values, old_metadata);
    assert_eq!(old.references.values, old_refs);
}

#[test]
fn final_scope_admission_stamps_actual_table_copies_once_and_keeps_upload_ranges() {
    let counter = AtomicU32::new(71);
    let (scene, mesh, bounds, old) = admitted(&counter);
    let mut plan = reset_plan(&old, &scene, &mesh, &bounds);
    let reference_ranges = plan.references.ranges.clone();
    let metadata_ranges = plan.metadata.ranges.clone();
    assert!(!reference_ranges.is_empty());
    assert!(!metadata_ranges.is_empty());
    plan.admit_scope_with(|slots| slots.admit_scope_from(&counter))
        .unwrap();
    assert_eq!(plan.identities.scope(), 72);
    assert!(plan.references.values.iter().all(|row| row.scope == 72));
    assert!(plan.metadata.values.iter().all(|row| row.scope == 72));
    assert_eq!(plan.identities.metadata, plan.metadata.values);
    assert_eq!(plan.references.ranges, reference_ranges);
    assert_eq!(plan.metadata.ranges, metadata_ranges);
    // 调用方误重复最终 checkpoint 也不能二次耗号或改变既定计划。
    plan.admit_scope_with(|_| panic!("已绑定计划不能再调用取号器"))
        .unwrap();
    assert_eq!(counter.load(Ordering::Relaxed), 73);
}

#[test]
fn exhausted_final_scope_returns_error_without_stamping_or_panicking() {
    let initial_counter = AtomicU32::new(91);
    let (scene, mesh, bounds, old) = admitted(&initial_counter);
    let mut plan = reset_plan(&old, &scene, &mesh, &bounds);
    let before_refs = plan.references.values.clone();
    let before_metadata = plan.metadata.values.clone();
    let exhausted = AtomicU32::new(u32::MAX);
    assert!(matches!(
        plan.admit_scope_with(|slots| slots.admit_scope_from(&exhausted)),
        Err(CanvasRenderError::SceneIdentityScopeExhausted)
    ));
    assert_eq!(plan.identities.scope(), 0);
    assert_eq!(plan.references.values, before_refs);
    assert_eq!(plan.metadata.values, before_metadata);
    assert_eq!(exhausted.load(Ordering::Relaxed), u32::MAX);
}

#[test]
fn future_storage_capacities_keep_retained_buffer_sizes_and_initial_growth() {
    let (scene, mesh, bounds) = inputs();
    let initial =
        GpuScenePlan::plan_initial(&wgpu::Limits::default(), true, &scene, &mesh, &bounds).unwrap();
    let caps = initial.planned_capacities([112, 16, 16, 32, 176]);
    assert!(caps[0] >= initial.transforms.values.len() as u64 * 112);
    assert!(caps[1] >= initial.appearances.values.len() as u64 * 16);
    assert!(caps[2] >= initial.references.values.len() as u64 * 16);
    assert!(caps[3] >= initial.metadata.values.len() as u64 * 48);
    assert!(caps[4] >= initial.materials.values.len() as u64 * 176);
    let retained = from_rows(&initial)
        .plan(&wgpu::Limits::default(), &scene, &mesh, &bounds)
        .unwrap();
    assert_eq!(retained.planned_capacities([1 << 20; 5]), [1 << 20; 5]);
}
