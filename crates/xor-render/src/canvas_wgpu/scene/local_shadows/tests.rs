//! 一个合并CPU合同：标准面投影、调度、严格策略、真实费用/图及同源Shader。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest},
    canvas_scene::*,
    canvas_wgpu::{camera::OrbitCamera, resource_budget::ResourceBudget, views::FrameViewsPlan},
    production::*,
};
fn projected(matrix: [[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    let v = [p[0], p[1], p[2], 1.0];
    let clip: [f32; 4] = std::array::from_fn(|r| matrix.iter().zip(v).map(|(c, v)| c[r] * v).sum());
    [clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]]
}
#[test]
fn e82_local_shadow_standard_projection_capacity_graph_and_material_source_are_closed() {
    assert_eq!(std::mem::size_of::<types::LocalShadowLookup>(), 3344);
    assert_eq!(std::mem::size_of::<types::LocalShadowRasterParams>(), 80);
    let mut point = CanvasSceneLight::new("point", CanvasLightKind::Point);
    point.range = 10.0;
    point.local_shadow.enabled = true;
    point.local_shadow.resolution = 128;
    point.spot_outer_angle_degrees = 0.0;
    assert!(
        crate::canvas_scene::light_validation::validate_light_fields(&point).is_ok(),
        "Point没有Spot角资格"
    );
    let matrices = projection::matrices(&point);
    for (m, d) in matrices.iter().zip([
        [1., 0., 0.],
        [-1., 0., 0.],
        [0., 1., 0.],
        [0., -1., 0.],
        [0., 0., 1.],
        [0., 0., -1.],
    ]) {
        let near = projected(*m, d.map(|x| x * 0.01));
        let far = projected(*m, d.map(|x| x * 10.0));
        assert!(near.iter().all(|v| v.abs() < 1e-4));
        assert!((far[2] - 1.0).abs() < 1e-5);
    }
    let mut bad = point.clone();
    bad.kind = CanvasLightKind::Directional;
    assert!(crate::canvas_scene::light_validation::validate_light_fields(&bad).is_err());
    bad.kind = CanvasLightKind::Spot;
    assert!(crate::canvas_scene::light_validation::validate_light_fields(&bad).is_err());
    bad.spot_outer_angle_degrees = 30.0;
    assert_eq!(projection::matrices(&bad).len(), 1);
    let requests = [RenderCanvasRequest {
        id: "view".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: Default::default(),
        view_camera: None,
    }];
    let views =
        FrameViewsPlan::plan(&requests, [64, 64], &OrbitCamera::default(), u32::MAX).unwrap();
    let source = CanvasSceneSnapshot {
        lights: (0..9)
            .map(|i| {
                let mut l = point.clone();
                l.id = format!("p{i}");
                l.local_shadow.priority = if i == 8 { 255 } else { 0 };
                l
            })
            .collect(),
        ..Default::default()
    };
    let g = geometry::prepare(&source, &views).unwrap();
    assert_eq!(
        (
            g.diagnostics.requested_families,
            g.diagnostics.selected_families,
            g.diagnostics.unselected_families,
            g.diagnostics.selected_faces
        ),
        (9, 8, 1, 48)
    );
    assert_eq!(g.families[0].light_index, 8);
    assert_eq!(g.families[1].light_index, 0);
    assert_eq!(g.lookup(0).counts, [8, 48, 128, 0]);
    let limits = wgpu::Limits::default();
    let bytes = 128u64 * 128 * 4 * 48 + 3344u64.div_ceil(256) * 256 * 16 + 256 * 48;
    let (budget, seed) = ResourceBudget::with_initial(bytes, 0);
    let allocation =
        allocation::AdmittedLocalShadowTargets::new(&limits, &budget, 128, 48).unwrap();
    assert_eq!(allocation.sizes.iter().sum::<u64>(), bytes);
    assert_eq!(budget.used_bytes(), bytes);
    assert!(
        allocation::AdmittedLocalShadowTargets::new(&limits, &budget, 128, 48).is_err(),
        "旧全部owner不得提前退款"
    );
    let layout = LocalShadowGraphLayout::new(
        LocalShadowGraphTexture {
            allocation_id: allocation.leases[0].id(),
            logical_bytes: allocation.sizes[0],
            resolution: 128,
            layers: 48,
        },
        LocalShadowGraphBuffer {
            allocation_id: allocation.leases[1].id(),
            logical_bytes: allocation.sizes[1],
            stride: allocation.strides[0],
        },
        LocalShadowGraphBuffer {
            allocation_id: allocation.leases[2].id(),
            logical_bytes: allocation.sizes[2],
            stride: allocation.strides[1],
        },
        vec![LocalShadowGraphView {
            output_slot: 0,
            dynamic_offset: 0,
            family_count: 8,
        }],
        vec![],
    )
    .unwrap();
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Disabled,
        ..Default::default()
    };
    let graph = CompiledProductionGraph::compile(config)
        .unwrap()
        .with_local_shadow_resources(config, std::sync::Arc::new(layout))
        .unwrap();
    assert!(graph.passes().contains(&ProductionPass::LocalShadowMap));
    assert!(
        graph
            .passes()
            .iter()
            .position(|p| *p == ProductionPass::LocalShadowMap)
            .unwrap()
            < graph
                .passes()
                .iter()
                .position(|p| *p == ProductionPass::HdrForward)
                .unwrap()
    );
    drop(allocation);
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);
    for storage in [false, true] {
        let src = shader::source(storage, SpecularAaMode::Disabled);
        let module = wgpu::naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        for name in ["vs_shadow", "vs_shadow_mask"] {
            assert!(module.entry_points.iter().any(|e| e.name == name));
        }
        for name in ["vs_shadow_visible", "vs_shadow_mask_visible"] {
            assert_eq!(module.entry_points.iter().any(|e| e.name == name), storage);
        }
        assert!(src.contains("local_shadow_raster.masks.x, local_shadow_raster.masks.y"));
    }
}
