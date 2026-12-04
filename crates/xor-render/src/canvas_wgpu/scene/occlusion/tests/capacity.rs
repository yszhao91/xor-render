//! 真实producer纯计划与限额；CPU通过不能代替GPU图像或寿命验收。
use super::super::*;

#[test]
fn actual_limits_and_full_floor_mip_capacity_are_preflighted() {
    let limits = wgpu::Limits::default();
    let layout = layout::PyramidLayout::new(&limits, [7, 5]).unwrap();
    assert_eq!(layout.mips, [[7, 5], [3, 2], [1, 1]]);
    assert_eq!([layout.depth_bytes, layout.hzb_bytes], [140, 168]);
    assert!(layout::PyramidLayout::new(&limits, [0, 1]).is_err());
    assert!(layout::PyramidLayout::new(&limits, [limits.max_texture_dimension_2d + 1, 1]).is_err());
    let recipes = recipes::RecipePlan::new(&limits, &layout).unwrap();
    assert_eq!(recipes.recipes.len(), 3);
    assert_eq!(recipes.packed().len() as u64, recipes.bytes);
    let odd = wgpu::Limits {
        max_buffer_size: 3001,
        max_storage_buffer_binding_size: 3001,
        ..limits
    };
    assert!(error::checked_buffer(&odd, "奇数原限制", 3000, true).is_ok());
    assert!(error::checked_buffer(&odd, "奇数实际绑定", 3001, true).is_err());
    let attributes_only = wgpu::Limits {
        max_storage_buffer_binding_size: 64,
        ..Default::default()
    };
    assert!(
        OcclusionCapabilities::new(&attributes_only, wgpu::Features::empty())
            .unsupported_reason
            .is_some()
    );
}

#[test]
fn low_actual_dispatch_axis_plans_every_pixel_without_truncation() {
    let limits = wgpu::Limits {
        max_compute_workgroups_per_dimension: 1,
        ..Default::default()
    };
    let layout = layout::PyramidLayout::new(&limits, [17, 11]).unwrap();
    let recipes = recipes::RecipePlan::new(&limits, &layout).unwrap();
    for (level, [width, height]) in layout.mips.iter().copied().enumerate() {
        let mut coverage = vec![0u32; (width * height) as usize];
        for r in recipes.recipes.iter().filter(|r| r.level as usize == level) {
            assert!(r.groups[0] <= 1 && r.groups[1] <= 1);
            for y in 0..r.groups[1] * 8 {
                for x in 0..r.groups[0] * 8 {
                    let [px, py] = [x + r.params.origin[0], y + r.params.origin[1]];
                    if px < width && py < height {
                        coverage[(py * width + px) as usize] += 1;
                    }
                }
            }
        }
        assert!(coverage.iter().all(|&n| n == 1));
    }
}

#[test]
fn disabled_and_no_render_allocate_nothing_and_dropped_plan_refunds() {
    use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::mesh::SceneMesh};
    let budget = ResourceBudget::with_initial(1024, 0).0;
    let state = OcclusionProducer::new(budget.clone());
    let mesh = SceneMesh::default();
    let disabled = planning::OcclusionPlanInputs {
        enabled: false,
        display_style: crate::canvas_scene::CanvasDisplayStyle::Shaded,
        storage_instances: true,
        mesh_revision: 1,
        mesh: &mesh,
        geometry_capacities: &[],
        capacities: planning::SeedInputCapacities {
            transforms: 112,
            appearances: 16,
            references: 16,
            metadata: 32,
            materials: 80,
        },
        extent: [0, 0],
        views: &[OcclusionViewDesc {
            slot: 0,
            rect: [0; 4],
        }],
    };
    let plan = state
        .plan(&Default::default(), wgpu::Features::empty(), disabled)
        .unwrap();
    assert!(matches!(
        plan.action,
        planning::FrameAction::NoWork { enabled: false, .. }
    ));
    assert_eq!(budget.used_bytes(), 0);
    let input = planning::OcclusionPlanInputs {
        enabled: true,
        display_style: crate::canvas_scene::CanvasDisplayStyle::Shaded,
        storage_instances: false,
        mesh_revision: 1,
        mesh: &mesh,
        geometry_capacities: &[],
        capacities: planning::SeedInputCapacities {
            transforms: 112,
            appearances: 16,
            references: 16,
            metadata: 32,
            materials: 80,
        },
        extent: [0, 0],
        views: &[],
    };
    let plan = state
        .plan(&Default::default(), wgpu::Features::empty(), input)
        .unwrap();
    assert!(matches!(plan.action, planning::FrameAction::NoWork { .. }));
    assert_eq!(budget.used_bytes(), 0);
    let mut r = budget.reserve(1024).unwrap();
    let lease = r.lease(100).unwrap();
    assert!(budget.reserve(1).is_err());
    drop(r);
    assert_eq!(budget.used_bytes(), 100);
    drop(lease);
    assert_eq!(budget.used_bytes(), 0);
}
