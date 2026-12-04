//! 两个最终扩展共存：验证实际编译Pass及依赖，不以保留DTO冒充保留执行。
use super::reflection_probes::{
    ReflectionProbeGraphAccess as ProbeAccess, ReflectionProbeGraphFormat as Format,
    ReflectionProbeGraphLayout as ProbeLayout, ReflectionProbeGraphResource as Resource,
};
use super::*;
use std::sync::Arc;

#[test]
fn e92_e93_joint_final_extensions_keep_both_actual_passes_in_either_order() {
    let config = ProductionRendererConfig {
        gpu_visibility: true,
        ..Default::default()
    };
    let hlod = Arc::new(
        HlodGraphLayout::new(
            1,
            [
                Some(HlodGraphBuffer {
                    source_allocation_id: 1,
                    source_bytes: 64,
                    frame_allocation_id: 2,
                    frame_bytes: 96,
                }),
                None,
            ],
        )
        .unwrap(),
    );
    let params = Resource {
        allocation_id: 10,
        logical_bytes: 64,
        extent: [1, 1],
        layers: 1,
        mip_count: 1,
        format: Format::Uniform,
    };
    let cube = Resource {
        allocation_id: 11,
        logical_bytes: 48,
        extent: [1, 1],
        layers: 6,
        mip_count: 1,
        format: Format::Rgba16Float,
    };
    let access = |resource, role, mode, extent, initialized_by| ProbeAccess {
        resource,
        access: EnvironmentGraphAccess {
            role,
            recipe_index: Some(0),
            mip: 0,
            face: None,
            origin: [0, 0],
            extent,
            mode,
            initialized_by,
        },
    };
    let probes = Arc::new(ProbeLayout {
        // 真实descriptor范围包含六面初始Copy，再单recipe写prefilter；其余面仍已初始化。
        writes: vec![params, cube],
        samples: vec![cube],
        cook: vec![
            access(
                params,
                EnvironmentGraphRole::RecipeParameters,
                crate::AccessMode::Read,
                [64, 1],
                Some(EnvironmentInitializationProof::EarlierInBatch),
            ),
            access(
                cube,
                EnvironmentGraphRole::Prefilter,
                crate::AccessMode::Write,
                [1, 1],
                None,
            ),
        ],
    });
    for hlod_last in [false, true] {
        let base = CompiledProductionGraph::compile_with_environment_and_occlusion_and_lod(
            config,
            EnvironmentGraphState::Legacy,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
        )
        .unwrap();
        let graph = if hlod_last {
            base.with_reflection_probe_resources(config, probes.clone())
                .unwrap()
                .with_hlod_cut_resources(config, hlod.clone())
                .unwrap()
        } else {
            base.with_hlod_cut_resources(config, hlod.clone())
                .unwrap()
                .with_reflection_probe_resources(config, probes.clone())
                .unwrap()
        };
        let passes = graph.passes();
        let index = |kind| passes.iter().position(|p| *p == kind).unwrap();
        for kind in [
            ProductionPass::HlodCutUpload,
            ProductionPass::ReflectionProbeCook,
        ] {
            assert_eq!(passes.iter().filter(|p| **p == kind).count(), 1);
        }
        assert!(index(ProductionPass::HlodCutUpload) < index(ProductionPass::GpuVisibility));
        assert!(index(ProductionPass::GpuVisibility) < index(ProductionPass::HdrForward));
        assert!(index(ProductionPass::SceneUpload) < index(ProductionPass::ReflectionProbeCook));
        assert!(index(ProductionPass::ReflectionProbeCook) < index(ProductionPass::HdrForward));
        assert_eq!(graph.hlod_layout(), &hlod);
        assert_eq!(graph.reflection_probe_layout(), &probes);
    }
}
