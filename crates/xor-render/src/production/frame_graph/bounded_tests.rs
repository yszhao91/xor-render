//! 图结构核对完整active独立读、candidate持久范围及源Copy计时归属。
use super::*;
use crate::AccessMode;

fn source_batch() -> EnvironmentBatchGraphPlan {
    EnvironmentBatchGraphPlan {
        device_epoch: 7,
        active_version_id: 10,
        active_parameters_allocation_id: Some(23),
        candidate_generation: 11,
        batch_id: 3,
        scope: EnvironmentBatchScope::SourceCopy,
        accesses: vec![EnvironmentGraphAccess {
            role: EnvironmentGraphRole::Panorama,
            recipe_index: None,
            mip: 0,
            face: None,
            origin: [0, 256],
            extent: [4096, 256],
            mode: AccessMode::Write,
            initialized_by: None,
        }],
    }
}

#[test]
fn partial_source_is_persistent_and_never_fragment_input_or_fake_cook() {
    let batch = source_batch();
    batch.validate().unwrap();
    let config = ProductionRendererConfig::default();
    let state = EnvironmentGraphState::Bounded {
        active_version_id: 10,
        candidate_generation: 11,
        batch_id: 3,
        cook_required: false,
    };
    let (graph, mapped) = assembly::build_batch(config, state, Some(&batch));
    assert!(!mapped
        .iter()
        .any(|(_, pass)| *pass == ProductionPass::EnvironmentCook));
    let candidate = graph
        .resources()
        .find(|r| r.name.starts_with("environment_candidate_"))
        .unwrap();
    assert!(!candidate.transient);
    let hdr = mapped
        .iter()
        .find(|(_, pass)| *pass == ProductionPass::HdrForward)
        .unwrap()
        .0;
    let hdr_pass = graph.passes().find(|p| p.id == hdr).unwrap();
    assert!(!hdr_pass.inputs.iter().any(|(id, _)| *id == candidate.id));
    assert_eq!(
        graph
            .resources()
            .filter(|r| r.name.starts_with("environment_active_e7_v10_"))
            .count(),
        5
    );
    let compiled =
        CompiledProductionGraph::compile_with_environment_batch(config, batch.clone()).unwrap();
    assert_eq!(compiled.environment_batch(), Some(&batch));
    assert!(CompiledProductionGraph::compile_with_environment(config, state).is_err());
}

#[test]
fn actual_cook_declares_only_its_initialized_input_and_precise_output() {
    let mut batch = source_batch();
    batch.scope = EnvironmentBatchScope::Cook;
    batch.accesses[0].recipe_index = Some(6);
    batch.accesses[0].mode = AccessMode::Read;
    batch.accesses[0].origin = [0, 0];
    batch.accesses[0].extent = [4096, 2048];
    assert!(batch.validate().is_err());
    batch.accesses[0].initialized_by = Some(EnvironmentInitializationProof::CompletedPrefix);
    batch.accesses.push(EnvironmentGraphAccess {
        role: EnvironmentGraphRole::SourceCube,
        recipe_index: Some(6),
        mip: 0,
        face: Some(2),
        origin: [0, 256],
        extent: [1024, 256],
        mode: AccessMode::Write,
        initialized_by: None,
    });
    let compiled = CompiledProductionGraph::compile_with_environment_batch(
        ProductionRendererConfig::default(),
        batch.clone(),
    )
    .unwrap();
    assert_eq!(
        compiled
            .passes()
            .iter()
            .filter(|p| **p == ProductionPass::EnvironmentCook)
            .count(),
        1
    );
    let state = compiled.environment_state();
    let (graph, mapped) =
        assembly::build_batch(ProductionRendererConfig::default(), state, Some(&batch));
    let cook_id = mapped
        .iter()
        .find(|(_, p)| *p == ProductionPass::EnvironmentCook)
        .unwrap()
        .0;
    let cook = graph.passes().find(|p| p.id == cook_id).unwrap();
    assert_eq!((cook.inputs.len(), cook.outputs.len()), (1, 1));
    let output = cook.outputs[0].0;
    assert!(graph
        .resources()
        .find(|r| r.id == output)
        .unwrap()
        .name
        .ends_with("SourceCube_mip0_faceSome(2)"));
    let hdr_id = mapped
        .iter()
        .find(|(_, p)| *p == ProductionPass::HdrForward)
        .unwrap()
        .0;
    assert!(!graph
        .passes()
        .find(|p| p.id == hdr_id)
        .unwrap()
        .inputs
        .iter()
        .any(|(id, _)| *id == output));
}

#[test]
fn invalid_source_scope_range_and_false_mapped_proof_are_rejected() {
    let mut batch = source_batch();
    batch.accesses[0].role = EnvironmentGraphRole::Diffuse;
    assert!(batch.validate().is_err());
    batch = source_batch();
    batch.accesses[0].origin[1] = u32::MAX;
    assert!(batch.validate().is_err());
    batch = source_batch();
    batch.scope = EnvironmentBatchScope::Cook;
    batch.accesses[0].recipe_index = Some(0);
    batch.accesses[0].initialized_by = Some(EnvironmentInitializationProof::MappedAtCreation);
    assert!(batch.validate().is_err());
    batch = source_batch();
    batch.scope = EnvironmentBatchScope::Idle;
    assert!(batch.validate().is_err());
}
