//! 空seed仍有真实Reverse-Z clear0/min计划；准入3张/块资源的Drop才构成退款合同。
use super::super::*;
use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::mesh::SceneMesh};

fn input<'a>(
    mesh: &'a SceneMesh,
    views: &'a [OcclusionViewDesc],
    storage: bool,
) -> OcclusionPlanInputs<'a> {
    OcclusionPlanInputs {
        enabled: true,
        display_style: crate::canvas_scene::CanvasDisplayStyle::Shaded,
        storage_instances: storage,
        mesh_revision: 1,
        mesh,
        geometry_capacities: &[
            crate::canvas_wgpu::scene::resources::geometry_pages::GeometryPageCapacity {
                vertices: 4,
                indices: 4,
            },
        ],
        capacities: SeedInputCapacities {
            transforms: 112,
            appearances: 16,
            references: 16,
            metadata: 48,
            materials: super::super::super::materials::MaterialParameters::BYTE_SIZE,
        },
        extent: [1, 1],
        views,
    }
}

#[test]
fn admitted_render_plan_drop_returns_all_three_actual_new_resource_tickets() {
    let mesh = SceneMesh::default();
    let views = [OcclusionViewDesc {
        slot: 0,
        rect: [0, 0, 1, 1],
    }];
    let limits = wgpu::Limits::default();
    let bytes = u64::from(limits.min_uniform_buffer_offset_alignment).max(32) + 8;
    let account = ResourceBudget::with_initial(bytes, 0).0;
    let state = OcclusionProducer::new(account.clone());
    let plan = state
        .plan(&limits, wgpu::Features::empty(), input(&mesh, &views, true))
        .unwrap();
    assert!(matches!(plan.action, planning::FrameAction::Render { .. }));
    assert_eq!(account.used_bytes(), bytes);
    drop(plan);
    assert_eq!(account.used_bytes(), 0);
    let account = ResourceBudget::with_initial(bytes - 1, 0).0;
    let state = OcclusionProducer::new(account.clone());
    assert!(matches!(
        state.plan(&limits, wgpu::Features::empty(), input(&mesh, &views, true)),
        Err(OcclusionProducerError::Budget { .. })
    ));
    assert_eq!(account.used_bytes(), 0);
}

#[test]
fn actual_attribute_shader_mode_is_unsupported_before_any_resource_reservation() {
    let mesh = SceneMesh::default();
    let views = [OcclusionViewDesc {
        slot: 0,
        rect: [0, 0, 1, 1],
    }];
    let account = ResourceBudget::with_initial(0, 0).0;
    let state = OcclusionProducer::new(account.clone());
    let plan = state
        .plan(
            &Default::default(),
            wgpu::Features::empty(),
            input(&mesh, &views, false),
        )
        .unwrap();
    assert!(matches!(
        plan.action,
        planning::FrameAction::NoWork {
            reason: Some(_),
            ..
        }
    ));
    assert_eq!(account.used_bytes(), 0);
}

#[test]
fn wireframe_actual_style_stops_before_layout_capacity_or_reservation() {
    let mesh = SceneMesh::default();
    let views = [OcclusionViewDesc {
        slot: 0,
        rect: [0; 4],
    }];
    let account = ResourceBudget::with_initial(0, 0).0;
    let state = OcclusionProducer::new(account.clone());
    let mut request = input(&mesh, &views, true);
    request.display_style = crate::canvas_scene::CanvasDisplayStyle::Wireframe;
    // 刻意无效的布局和零预算：style fail-open必须先于所有资源计划与新分配。
    request.extent = [0, 0];
    let plan = state
        .plan(&Default::default(), wgpu::Features::empty(), request)
        .unwrap();
    assert!(matches!(
        plan.action,
        planning::FrameAction::NoWork {
            reason: Some(_),
            enabled: true
        }
    ));
    assert!(!plan.has_render_work());
    assert_eq!(account.used_bytes(), 0);
}
