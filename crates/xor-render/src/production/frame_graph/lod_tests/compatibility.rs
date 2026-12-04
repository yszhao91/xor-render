use super::support::*;

#[test]
fn disabled_lod_preserves_frozen_resource_pass_and_access_ids() {
    for visibility in [false, true] {
        for bloom in [false, true] {
            let mut config = config();
            config.gpu_visibility = visibility;
            config.bloom.enabled = bloom;
            let old = super::super::legacy_occlusion_baseline::build(
                config,
                EnvironmentGraphState::Ready,
            )
            .0;
            let actual = super::super::assembly::build_with_lod(
                config,
                EnvironmentGraphState::Ready,
                None,
                OcclusionGraphState::Disabled,
                MeshLodGraphState::Disabled,
            )
            .0;
            assert_eq!(canonical(&actual), canonical(&old));
        }
    }
}

#[test]
fn legacy_entry_never_infers_lod_from_supported_visibility() {
    let compiled =
        CompiledProductionGraph::compile_with_environment(config(), EnvironmentGraphState::Ready)
            .unwrap();
    assert_eq!(compiled.mesh_lod_state(), MeshLodGraphState::Disabled);
    assert!(compiled.passes().contains(&ProductionPass::GpuVisibility));
    assert!(!compiled.passes().contains(&ProductionPass::GpuMeshLod));
}

#[test]
fn unsupported_visibility_or_actual_m1_rejects_lod_before_graph_encoding() {
    let mut unsupported = config();
    unsupported.gpu_visibility = false;
    for (config, occlusion) in [
        (unsupported, OcclusionGraphState::Disabled),
        (
            config(),
            OcclusionGraphState::Render {
                seed_nonempty: true,
                view_count: 1,
            },
        ),
        (
            config(),
            OcclusionGraphState::Render {
                seed_nonempty: false,
                view_count: 1,
            },
        ),
    ] {
        assert!(
            CompiledProductionGraph::compile_with_environment_and_occlusion_and_lod(
                config,
                EnvironmentGraphState::Ready,
                occlusion,
                MeshLodGraphState::Render,
            )
            .is_err()
        );
    }
}
