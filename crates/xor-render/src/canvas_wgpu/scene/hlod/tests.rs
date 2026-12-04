//! 原生产WGSL/实际资源图和保守数值合同；GPU消费由独立集中合同检验。
use super::*;
use crate::production::{
    CompiledProductionGraph, EnvironmentGraphState, HlodGraphBuffer, HlodGraphLayout,
    MeshLodGraphState, OcclusionGraphState, ProductionPass, ProductionRendererConfig,
};
use wgpu::naga;
#[test]
fn hlod_cut_shader_graph_and_conservative_cpu_contract_are_same_frame() {
    // 各组都远：父proxy独占；切近父远子时该子替代自己的fine，兄弟保留。
    let mut rows = vec![
        [0, 1, 1, 1, 0, 0, 0, 0],
        [1, 1, 1, 1, 0, 0, 0, 0],
        [1, 0, 1, 1, 0, 0, 0, 0],
    ];
    let p = 1 << 31;
    assert!(cut::visible(&rows, p | 1, 0));
    for role in [1, 2, 3, p | 2, p | 3] {
        assert!(!cut::visible(&rows, role, 0));
    }
    rows[0][1] = 0;
    assert!(cut::visible(&rows, p | 2, 0));
    assert!(!cut::visible(&rows, 2, 0));
    assert!(cut::visible(&rows, 3, 0));
    assert!(!cut::visible(&rows, p | 3, 0));
    assert!(cut::visible(&rows, 2, 1));
    assert!(!cut::visible(&rows, p | 2, 1));
    let old = cut::digest(&rows, 0);
    assert_eq!(cut::digest(&rows, 1), [0; 32]);
    rows[1][1] = 0;
    assert_ne!(old, cut::digest(&rows, 0));
    rows[0][3] = 2;
    assert!(cut::visible(&rows, 2, 0));
    assert!(!cut::visible(&rows, p | 2, 0));
    let box_ = super::super::bounds::SceneAabb {
        minimum: [-1.; 3],
        maximum: [1.; 3],
        occlusion_padding: None,
    };
    assert!(!cut::beyond(box_, [0.; 3], 10.));
    assert!(!cut::beyond(box_, [11., 0., 0.], 10.));
    assert!(cut::beyond(box_, [11.01, 0., 0.], 10.));
    assert!(!cut::beyond(box_, [f32::NAN, 0., 0.], 10.));
    let bad = super::super::bounds::SceneAabb {
        minimum: [f32::NAN; 3],
        ..box_
    };
    assert!(!cut::beyond(bad, [100.; 3], 10.));
    for source in [
        super::super::visibility::shader_source::source(false),
        super::super::visibility::shader_source::source(true),
        super::super::visibility::lod::shader_source::count_with_occlusion(false),
    ] {
        let module = naga::front::wgsl::parse_str(&source).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
    let descriptor = HlodGraphBuffer {
        source_allocation_id: 1,
        source_bytes: 64,
        frame_allocation_id: 2,
        frame_bytes: 96,
    };
    let config = ProductionRendererConfig {
        gpu_visibility: true,
        ..Default::default()
    };
    for route in 0..2 {
        let mut buffers = [None, None];
        buffers[route] = Some(descriptor);
        let layout = Arc::new(HlodGraphLayout::new(1, buffers).unwrap());
        let lod = if route == 1 {
            MeshLodGraphState::Render
        } else {
            MeshLodGraphState::Disabled
        };
        let graph = CompiledProductionGraph::compile_with_environment_and_occlusion_and_lod(
            config,
            EnvironmentGraphState::Legacy,
            OcclusionGraphState::Disabled,
            lod,
        )
        .unwrap()
        .with_hlod_cut_resources(config, layout)
        .unwrap();
        let passes = graph.passes();
        let upload = passes
            .iter()
            .position(|p| *p == ProductionPass::HlodCutUpload)
            .unwrap();
        let consumer = if route == 1 {
            ProductionPass::GpuMeshLod
        } else {
            ProductionPass::GpuVisibility
        };
        assert!(upload < passes.iter().position(|p| *p == consumer).unwrap());
    }
    assert!(
        HlodGraphLayout::new(
            1,
            [
                Some(HlodGraphBuffer {
                    frame_bytes: 95,
                    ..descriptor
                }),
                None
            ]
        )
        .is_err()
    );
    assert!(
        HlodGraphLayout::new(
            1,
            [
                Some(HlodGraphBuffer {
                    frame_allocation_id: 1,
                    ..descriptor
                }),
                None
            ]
        )
        .is_err()
    );
    // 真旧全活额度：旧64、新96及CPU尾32同时收费，一字节不足就原子拒绝。
    let budget = crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial_parts(191, []).0;
    let mut reserve = budget.reserve(64).unwrap();
    let source = reserve.lease(64).unwrap();
    assert!(
        CatalogPlan::plan(
            &wgpu::Limits::default(),
            &budget,
            &source,
            Arc::from([[0; 8]]),
            None
        )
        .is_err()
    );
    assert_eq!(budget.used_bytes(), 64);
    drop(source);
    assert_eq!(budget.used_bytes(), 0);
}
