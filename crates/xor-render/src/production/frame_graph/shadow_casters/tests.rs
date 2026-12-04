//! 独立caster拓扑和非法实际目录的组合合同，不靠模块名证明GPU执行。
use super::*;
use crate::production::{
    CompiledProductionGraph, EnvironmentGraphState, MaterialGraphLayout, MeshLodGraphState,
    OcclusionGraphState, ProductionPass, ProductionRendererConfig, ShadowGraphFamily,
};
use std::sync::Arc;

#[test]
fn shadow_caster_graph_is_independent_and_rejects_invalid_actual_directory() {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        ..Default::default()
    };
    let shadows: Arc<[ShadowGraphFamily]> = (0..2)
        .map(|i| ShadowGraphFamily {
            name: format!("shadow_{i}"),
            allocation_id: 50 + i,
            resolution: 512,
            cascade_count: 1,
            logical_bytes: 4 * 512 * 512,
        })
        .collect::<Vec<_>>()
        .into();
    use ShadowCasterGraphRole::*;
    let layout = ShadowCasterGraphLayout {
        family_count: 2,
        cascade_count: 1,
        route_count: 2,
        buffers: [
            Params, Catalog, ScanStages, Scratch, Visible, Indirect, Bases,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, role)| ShadowCasterGraphBuffer {
            role,
            allocation_id: 100 + i as u64,
            logical_bytes: 256,
        })
        .collect(),
    };
    let compile = |layout: ShadowCasterGraphLayout| {
        CompiledProductionGraph::compile_with_shadow_casters(
            config,
            EnvironmentGraphState::Legacy,
            None,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
            Arc::from([]),
            shadows.clone(),
            Arc::new(MaterialGraphLayout::default()),
            Arc::new(layout),
        )
    };
    let graph = compile(layout.clone()).expect("独立caster不要求主GPU可见性存在");
    let position = |p| graph.passes().iter().position(|x| *x == p).unwrap();
    assert!(!graph.passes().contains(&ProductionPass::GpuVisibility));
    assert!(position(ProductionPass::ShadowCasterSelection) < position(ProductionPass::ShadowMap));
    assert!(position(ProductionPass::ShadowMap) < position(ProductionPass::HdrForward));
    assert_eq!(graph.shadow_caster_layout().as_ref(), &layout);
    let (shared, _) = super::super::assembly::build_with_shadow_caster_resources(
        ProductionRendererConfig {
            gpu_visibility: true,
            ..config
        },
        EnvironmentGraphState::Legacy,
        None,
        OcclusionGraphState::Disabled,
        MeshLodGraphState::Disabled,
        &[],
        &shadows,
        &MaterialGraphLayout::default(),
        &layout,
    );
    for name in [
        "world_object_bounds",
        "draw_object_refs",
        "object_identity_meta",
    ] {
        assert_eq!(shared.resources().filter(|row| row.name == name).count(), 1);
    }
    let mut invalid = layout.clone();
    invalid.buffers[1].allocation_id = invalid.buffers[0].allocation_id;
    assert!(compile(invalid).is_err(), "两角色不能伪装一个实际分配");
    let mut invalid = layout.clone();
    invalid.buffers[0].logical_bytes = 0;
    assert!(
        compile(invalid).is_err(),
        "实际零容量不可冒称可供Compute读取"
    );
    let mut invalid = layout.clone();
    invalid.family_count = 1;
    assert!(
        compile(invalid).is_err(),
        "输出槽数必须匹配真实ShadowFamily"
    );
    let mut invalid = layout;
    invalid.family_count = 0;
    assert!(compile(invalid).is_err(), "Direct不能带伪producer缓冲");
    let direct = compile(ShadowCasterGraphLayout::default()).unwrap();
    assert!(!direct
        .passes()
        .contains(&ProductionPass::ShadowCasterSelection));
}
