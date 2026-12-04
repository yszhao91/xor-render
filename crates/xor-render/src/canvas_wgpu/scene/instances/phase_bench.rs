//! 同一Release测试二进制的CPU计划消融；无GPU、无产品策略开关，数据生成不计时。
use super::super::bounds::BoundsChanges;
use super::phase_reference::{fixture, plan as reference, vec_bytes, Fixture, FrozenChanges};
use super::*;
use web_time::Instant;

const MODES: [&str; 4] = ["frozen_e30", "reserve_only", "compact_only", "current"];
const CASES: [(&str, usize); 7] = [
    ("translation", 1),
    ("translation", 10),
    ("translation", 100),
    ("selection", 1),
    ("selection", 10),
    ("selection", 100),
    ("rotation", 10),
];

enum Plan {
    Reference(FrozenChanges),
    Current(InstanceChanges),
}

impl Plan {
    fn writes(&self) -> &[(u32, SceneInstance)] {
        match self {
            Self::Reference(plan) => &plan.writes,
            Self::Current(plan) => &plan.writes,
        }
    }

    fn capacity(&self) -> [usize; 5] {
        match self {
            Self::Reference(plan) => plan.capacity(),
            Self::Current(plan) => [
                plan.states.capacity(),
                plan.writes.capacity(),
                plan.transforms.capacity(),
                std::mem::size_of::<(usize, usize)>(),
                vec_bytes(&plan.states)
                    + vec_bytes(&plan.writes)
                    + vec_bytes(&plan.transforms)
                    + vec_bytes(&plan.surfaces)
                    + vec_bytes(&plan.materials),
            ],
        }
    }
}

fn changed(
    base: &CanvasSceneSnapshot,
    kind: &str,
    percent: usize,
) -> (CanvasSceneSnapshot, HashSet<usize>) {
    let mut scene = base.clone();
    let count = (scene.objects.len() * percent).div_ceil(100);
    let pending = (0..count)
        .map(|i| i * scene.objects.len() / count)
        .collect::<HashSet<_>>();
    for &index in &pending {
        match kind {
            "translation" => scene.objects[index].position[1] = 1.0,
            "selection" => scene.objects[index].selected = true,
            "rotation" => scene.objects[index].rotation_degrees = [17.0, 29.0, -11.0],
            _ => unreachable!(),
        }
    }
    (scene, pending)
}

fn ns(started: Instant) -> u64 {
    started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64
}

/// 包含生产路径的HashSet排序、身份检查、矩阵/法线准备、边界计划与全部实例数值预检。
/// GPU资源预检/上传、Delta接收/提交/refit、drop与JSON生成均排除，四组合同相同。
fn measure(
    fixture: &Fixture,
    scene: &CanvasSceneSnapshot,
    pending: &HashSet<usize>,
    mode: usize,
) -> (Plan, BoundsChanges, serde_json::Value) {
    preparation::ORDER_CAPACITY.with(|capacity| capacity.set((0, 0)));
    let total_started = Instant::now();
    let instance_started = Instant::now();
    let mut indices = pending.iter().copied().collect::<Vec<_>>();
    indices.sort_unstable();
    let plan = match mode {
        0 => Plan::Reference(
            reference::<false>(&fixture.cache, scene, &indices, &fixture.mesh).unwrap(),
        ),
        1 => Plan::Reference(
            reference::<true>(&fixture.cache, scene, &indices, &fixture.mesh).unwrap(),
        ),
        2 => Plan::Current(
            fixture
                .cache
                .plan_delta_unreserved(scene, &indices, &fixture.mesh)
                .unwrap(),
        ),
        3 => Plan::Current(
            fixture
                .cache
                .plan_delta_with_mesh(
                    scene,
                    &indices,
                    CanvasGizmoMode::Hidden,
                    true,
                    &fixture.mesh,
                )
                .unwrap(),
        ),
        _ => unreachable!(),
    };
    let instance_ns = ns(instance_started);
    let bounds_started = Instant::now();
    let bounds = match &plan {
        Plan::Reference(plan) => {
            fixture
                .bounds
                .plan_delta_frozen(scene, &indices, &plan.transforms)
        }
        Plan::Current(plan) => {
            fixture
                .bounds
                .plan_delta_prepared(scene, &indices, plan.prepared_transforms())
        }
    }
    .unwrap()
    .unwrap();
    let bounds_ns = ns(bounds_started);
    let validation_started = Instant::now();
    for (slot, instance) in plan.writes() {
        validate_instance(
            instance,
            fixture.mesh.instance_objects[*slot as usize]
                .as_deref()
                .unwrap_or("__xor_gizmo"),
        )
        .unwrap();
    }
    let validation_ns = ns(validation_started);
    let total_ns = ns(total_started);
    let [states, writes, transforms, transform_element_bytes, plan_bytes] = plan.capacity();
    let (sort_keys, sort_destinations) =
        preparation::ORDER_CAPACITY.with(|capacity| capacity.get());
    let row = serde_json::json!({
        "mode": MODES[mode], "instance_plan_ns": instance_ns, "bounds_plan_ns": bounds_ns,
        "validation_ns": validation_ns, "total_ns": total_ns,
        "ordered_indices_capacity": indices.capacity(), "states_capacity": states,
        "writes_capacity": writes, "transforms_capacity": transforms,
        "transform_element_bytes": transform_element_bytes, "plan_capacity_bytes": plan_bytes,
        "bounds_capacity_bytes": bounds.planned_capacity_bytes(),
        "sort_key_capacity": sort_keys, "sort_destination_capacity": sort_destinations,
        "ordered_indices_capacity_bytes": vec_bytes(&indices),
        "sort_key_capacity_bytes": sort_keys * std::mem::size_of::<(u32, usize)>(),
        "sort_destination_capacity_bytes": sort_destinations * std::mem::size_of::<usize>(),
        "writes_len": plan.writes().len(), "bounds_len": bounds.len(),
    });
    (plan, bounds, row)
}

fn order(iteration: usize) -> [usize; 4] {
    // Williams顺序及反向轮换：每组等量占四个位置，轮内各有向邻接对等量。
    let base = [0, 1, 3, 2];
    core::array::from_fn(|slot| {
        let slot = if iteration % 8 < 4 { slot } else { 3 - slot };
        (iteration % 4 + base[slot]) % 4
    })
}

fn checked_round(
    fixture: &Fixture,
    scene: &CanvasSceneSnapshot,
    pending: &HashSet<usize>,
    iteration: usize,
) -> Vec<serde_json::Value> {
    let mut measured = order(iteration).map(|mode| (mode, measure(fixture, scene, pending, mode)));
    measured.sort_unstable_by_key(|(mode, _)| *mode);
    let Plan::Reference(reference) = &measured[0].1 .0 else {
        unreachable!()
    };
    for (_, (plan, bounds, _)) in &measured[1..] {
        match plan {
            Plan::Reference(plan) => reference.assert_reference(plan),
            Plan::Current(plan) => reference.assert_current(plan),
        }
        measured[0].1 .1.assert_same(bounds);
    }
    measured.into_iter().map(|(_, (_, _, row))| row).collect()
}

fn single_plan_round(
    fixture: &Fixture,
    scene: &CanvasSceneSnapshot,
    pending: &HashSet<usize>,
    iteration: usize,
) -> Vec<serde_json::Value> {
    order(iteration)
        .into_iter()
        .map(|mode| {
            let (plan, bounds, row) = measure(fixture, scene, pending, mode);
            // 容量在measure返回前记录；下一组开始前释放计划，匹配生产单计划寿命。
            drop(bounds);
            drop(plan);
            row
        })
        .collect()
}

#[test]
fn phase_ablation_matches_frozen_e30_for_sparse_dense_and_reordered_batches() {
    let fixture = fixture(97, true);
    assert_eq!(fixture.mesh.batches.len(), 2);
    let cached_bytes = fixture.cache.capacity_bytes();
    let root = fixture.bounds.root();
    for (iteration, (kind, percent)) in CASES.into_iter().enumerate() {
        let (scene, pending) = changed(&fixture.scene, kind, percent);
        checked_round(&fixture, &scene, &pending, iteration);
    }
    assert_eq!(fixture.cache.capacity_bytes(), cached_bytes);
    assert_eq!(
        fixture.bounds.root(),
        root,
        "测量与被取消计划不得提交持久状态"
    );
}

#[test]
#[ignore = "父会话串行运行Release CPU消融：32正式样本+8预热；无GPU"]
fn cpu_phase_ablation_release() {
    if cfg!(debug_assertions) {
        panic!("必须使用Release测试二进制");
    }
    let count = std::env::var("XOR_RENDER_CPU_PHASE_INSTANCES")
        .ok()
        .map(|value| value.parse::<usize>().unwrap())
        .unwrap_or(100_000);
    assert!((100..=1_000_000).contains(&count));
    let selected = std::env::var("XOR_RENDER_CPU_PHASE_CASE").ok();
    let fixture = fixture(count, false);
    assert_eq!(
        fixture.mesh.batches.len(),
        1,
        "数值材质参数不拆分Storage批次"
    );
    let cases = CASES
        .into_iter()
        .filter(|(kind, percent)| {
            selected
                .as_ref()
                .is_none_or(|selected| *selected == format!("{kind}:{percent}"))
        })
        .collect::<Vec<_>>();
    assert!(!cases.is_empty(), "用translation:10等已定义场景筛选");
    for (kind, percent) in cases {
        let (scene, pending) = changed(&fixture.scene, kind, percent);
        // 全量逐项对照只在正式采样前执行；不把同时保留四份计划的峰值带进计时。
        checked_round(&fixture, &scene, &pending, 0);
        for iteration in 0..8 {
            single_plan_round(&fixture, &scene, &pending, iteration);
        }
        let samples = (0..32)
            .map(|iteration| {
                serde_json::json!({
                    "iteration": iteration, "mode_order": order(iteration),
                    "measurements": single_plan_round(&fixture, &scene, &pending, iteration),
                })
            })
            .collect::<Vec<_>>();
        println!(
            "CPU_PHASE_CASE {}",
            serde_json::json!({
                "schema": 1, "instances": count, "kind": kind, "percent": percent,
                "changed": pending.len(), "samples": 32, "warmup_rounds": 8,
                "storage_material_parameters": true, "draw_batches": fixture.mesh.batches.len(),
                "retained_plans_per_round": 1, "rows": samples,
            })
        );
    }
}
