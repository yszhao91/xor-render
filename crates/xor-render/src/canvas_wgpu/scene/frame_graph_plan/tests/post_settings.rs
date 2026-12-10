//! Bloom开关属于真实图拓扑身份；放弃候选不改变旧图。
use super::*;

#[test]
fn bloom_toggle_recompiles_graph_and_discard_does_not_publish() {
    let original = config();
    let current = CompiledProductionGraph::compile(original).unwrap();
    let mut enabled = original;
    enabled.bloom.enabled = true;
    for _ in 0..2 {
        let plan = compile_joint(
            &current,
            enabled,
            EnvironmentPlannedGraph::Immediate(EnvironmentGraphState::Legacy),
            OcclusionGraphState::Disabled,
        )
        .unwrap();
        assert!(matches!(plan, SceneFrameGraphPlan::Replace(_)));
        assert!(!current.passes().contains(&ProductionPass::BloomExtract));
        drop(plan);
    }
    let with_bloom = CompiledProductionGraph::compile(enabled).unwrap();
    assert!(matches!(
        compile_joint(
            &with_bloom,
            original,
            EnvironmentPlannedGraph::Immediate(EnvironmentGraphState::Legacy),
            OcclusionGraphState::Disabled
        )
        .unwrap(),
        SceneFrameGraphPlan::Replace(_)
    ));
}
