//! 真CPU拓扑与有界状态机/费用合同；实际GPU消费由独立综合验证。
use super::*;
use crate::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    canvas_wgpu::{
        resource_budget::ResourceBudget,
        scene::{
            bounds::SceneBounds,
            mesh::{PrimitiveMeshes, SceneMesh},
        },
    },
    production::{SpatialMaintenanceMode, SpatialMaintenanceSettings},
};
use std::collections::{HashMap, HashSet};
#[test]
fn e89_bounded_rebuild_keeps_source_csr_current_bounds_and_paid_capacity() {
    assert_eq!(
        SpatialMaintenanceMode::default(),
        SpatialMaintenanceMode::RefitOnly
    );
    for invalid in [
        SpatialMaintenanceSettings {
            work_items_per_frame: 511,
            ..Default::default()
        },
        SpatialMaintenanceSettings {
            changed_sources_before_rebuild: 0,
            ..Default::default()
        },
        SpatialMaintenanceSettings {
            root_area_growth: f32::NAN,
            ..Default::default()
        },
    ] {
        assert!(invalid.validate().is_err(), "休眠作者值也拒绝");
    }
    let mut source = CanvasSceneSnapshot {
        objects: (0..1025)
            .map(|i| {
                let mut o = CanvasSceneObject::new(format!("source-{i}"), CanvasSceneShape::Cube);
                o.position = [(i % 33) as f32 * 2., (i / 33) as f32 * 3., 0.];
                if i % 7 == 0 {
                    o.scale = [-1., 1., 0.5];
                }
                o
            })
            .collect(),
        ..Default::default()
    };
    let mut bounds = SceneBounds::build(&source, &PrimitiveMeshes::new(), &HashMap::new()).unwrap();
    let mut mesh = SceneMesh {
        instance_objects: source.objects.iter().map(|o| Some(o.id.clone())).collect(),
        ..Default::default()
    };
    mesh.instance_objects
        .extend([Some(source.objects[13].id.clone()), None]);
    let old = SpatialTree::build(&mesh, &bounds);
    let (tiny, _) = ResourceBudget::with_initial(1, 0);
    assert!(builder::BuildJob::new(&old, &bounds, &tiny, &wgpu::Limits::default(), 4096).is_none());
    assert_eq!(tiny.used_bytes(), 0, "失败计划不泄漏额度");
    let (budget, _) = ResourceBudget::with_initial(64 * 1024 * 1024, 0);
    let mut job =
        builder::BuildJob::new(&old, &bounds, &budget, &wgpu::Limits::default(), 4096).unwrap();
    assert_eq!(
        budget.used_bytes(),
        job.cpu_lease.bytes() + job.scratch_lease.bytes() + job.gpu_lease.bytes()
    );
    let mut frames = 0;
    while !job.ready() {
        let processed = job.step(&old, &bounds, 512, None);
        assert!(processed <= 512);
        frames += 1;
        assert!(frames < 256);
    }
    assert!(frames > 1, "不是终帧整树排序");
    assert_eq!(job.cpu_capacity_bytes(), job.cpu_lease.bytes());
    let tree = &job.tree;
    let mut draws = tree.permutation.clone();
    draws.sort_unstable();
    assert_eq!(
        draws,
        (0..mesh.instance_objects.len() as u32).collect::<Vec<_>>()
    );
    let mut end = 0;
    for &root in &tree.roots {
        let node = tree.nodes[root as usize];
        assert_eq!(node.links[2], end);
        end = node.links[3];
    }
    assert_eq!(end as usize, mesh.instance_objects.len());
    for source_index in 0..bounds.len() {
        let actual = &tree.source_leaves[tree.source_offsets[source_index] as usize
            ..tree.source_offsets[source_index + 1] as usize];
        let mut expected = vec![];
        for (i, &draw) in tree.permutation.iter().enumerate() {
            if tree.draw_sources[draw as usize] == source_index as u32 {
                expected.push((tree.nodes.len() / 2 + i / 64) as u32);
            }
        }
        assert_eq!(actual, expected, "CSR保同源多draw原身份");
    }
    assert!(
        tree.nodes
            .iter()
            .skip(1)
            .filter(|n| n.links[2] != n.links[3])
            .all(|n| n.minimum[3] == 0.),
        "新排列未复填实际bounds前未知节点保持fail-open"
    );
    let mut state = Warmup {
        cursor: job.leaf_base,
        leaves_done: false,
    };
    loop {
        let plan = warmup::plan(&job.tree, &state, &bounds, 512).unwrap();
        assert!(plan.work <= 512);
        for (i, node) in plan.refit.writes {
            job.tree.nodes[i] = node;
        }
        // 半途变化必须走原refit到已认证叶及祖先，不能等完整warmup再纠正。
        if source.objects[13].position[0] < 1000. {
            source.objects[13].position = [10000., -1000., 250.];
            let delta = bounds
                .plan_delta(&source, &HashSet::from([13]))
                .unwrap()
                .unwrap();
            for (i, node) in job.tree.plan_refit(&bounds, &delta).writes {
                job.tree.nodes[i] = node;
            }
            bounds.commit(delta);
        }
        if let Some(next) = plan.next {
            state = next;
        } else {
            break;
        }
    }
    for node in job.tree.nodes.iter().skip(1).filter(|n| n.minimum[3] != 0.) {
        for &draw in &job.tree.permutation[node.links[2] as usize..node.links[3] as usize] {
            let bound = bounds
                .world_at(job.tree.draw_sources[draw as usize] as usize)
                .unwrap();
            for axis in 0..3 {
                assert!(node.minimum[axis] <= bound.minimum[axis]);
                assert!(node.maximum[axis] >= bound.maximum[axis]);
            }
        }
    }
    drop(job);
    assert_eq!(
        budget.used_bytes(),
        0,
        "候选GPU/CPU/scratch最后owner精确退款"
    );
}
