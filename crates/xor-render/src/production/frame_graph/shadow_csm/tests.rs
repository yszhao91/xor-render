//! 一次核对真实array容量、两Uniform访问、caster依赖与错误目录；不代替GPU测量。
use super::*;
use crate::{
    production::{
        CompiledProductionGraph, DirectionalShadowMode, EnvironmentGraphState, MaterialGraphLayout,
        MeshLodGraphState, OcclusionGraphState, ProductionPass, ShadowCasterGraphBuffer,
        ShadowCasterGraphRole,
    },
    AccessMode,
};
use std::sync::Arc;

#[test]
fn csm_graph_matches_array_uniforms_routes_and_rejects_inconsistent_owners() {
    use ShadowCasterGraphRole::*;
    for (mode, k) in [
        (DirectionalShadowMode::Cascades2, 2),
        (DirectionalShadowMode::Cascades4, 4),
    ] {
        let config = ProductionRendererConfig {
            directional_shadow_mode: mode,
            gpu_visibility: false,
            ..Default::default()
        };
        let families: Arc<[ShadowGraphFamily]> = (0..2)
            .map(|i| ShadowGraphFamily {
                name: format!("csm_array_{i}"),
                allocation_id: i + 1,
                resolution: 512,
                cascade_count: k,
                logical_bytes: 4 * 512 * 512 * u64::from(k),
            })
            .collect::<Vec<_>>()
            .into();
        let casters = ShadowCasterGraphLayout {
            family_count: 2,
            cascade_count: k,
            route_count: 2 * k,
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
        let csm = ShadowCsmGraphLayout {
            family_count: 2,
            cascade_count: k,
            params: Some(ShadowCsmGraphBuffer {
                allocation_id: 10,
                stride: 512,
                logical_bytes: 1024,
            }),
            selectors: Some(ShadowCsmGraphBuffer {
                allocation_id: 11,
                stride: 256,
                logical_bytes: 256 * u64::from(k),
            }),
        };
        let compile = |layout: ShadowCsmGraphLayout, routes: ShadowCasterGraphLayout| {
            CompiledProductionGraph::compile_with_shadow_csm_resources(
                config,
                EnvironmentGraphState::Legacy,
                None,
                OcclusionGraphState::Disabled,
                MeshLodGraphState::Disabled,
                Arc::from([]),
                families.clone(),
                Arc::new(MaterialGraphLayout::default()),
                Arc::new(routes),
                Arc::new(layout),
            )
        };
        let compiled = compile(csm.clone(), casters.clone()).unwrap();
        let position = |pass| compiled.passes().iter().position(|p| *p == pass).unwrap();
        assert!(
            position(ProductionPass::ShadowCasterSelection) < position(ProductionPass::ShadowMap)
        );
        assert!(position(ProductionPass::ShadowMap) < position(ProductionPass::HdrForward));
        assert_eq!(compiled.shadow_csm_layout().as_ref(), &csm);
        let (graph, _) = super::super::assembly::build_with_shadow_csm_resources(
            config,
            EnvironmentGraphState::Legacy,
            None,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
            &[],
            &families,
            &MaterialGraphLayout::default(),
            &casters,
            &csm,
        );
        let shadow = graph.passes().find(|p| p.name == "ShadowMap").unwrap();
        let hdr = graph.passes().find(|p| p.name == "HdrForward").unwrap();
        for family in families.iter() {
            let allocation = graph.resources().find(|r| r.name == family.name).unwrap();
            assert_eq!(allocation.size, Some(family.logical_bytes));
            assert!(shadow.outputs.contains(&(allocation.id, AccessMode::Write)));
            assert!(hdr.inputs.contains(&(allocation.id, AccessMode::Read)));
        }
        for (name, bytes, hdr_reads) in [
            ("shadow_csm_params_10", 1024, true),
            ("shadow_csm_selectors_11", 256 * u64::from(k), false),
        ] {
            let uniform = graph.resources().find(|r| r.name == name).unwrap();
            assert_eq!(uniform.size, Some(bytes));
            assert!(shadow.inputs.contains(&(uniform.id, AccessMode::Read)));
            assert_eq!(
                hdr.inputs.contains(&(uniform.id, AccessMode::Read)),
                hdr_reads
            );
        }
        assert!(graph.topological_sort().is_ok());
        let mut invalid = csm.clone();
        invalid.params.as_mut().unwrap().allocation_id = 1;
        assert!(compile(invalid, casters.clone()).is_err());
        let mut invalid = csm.clone();
        invalid.selectors.as_mut().unwrap().logical_bytes -= 1;
        assert!(compile(invalid, casters.clone()).is_err());
        let mut invalid = csm.clone();
        invalid.params.as_mut().unwrap().stride = 384;
        assert!(compile(invalid, casters.clone()).is_err());
        let mut invalid = casters.clone();
        invalid.cascade_count = 1;
        invalid.route_count = 2;
        assert!(compile(csm.clone(), invalid).is_err());
        assert!(compile(ShadowCsmGraphLayout::default(), casters).is_err());
        assert!(
            compile(csm, ShadowCasterGraphLayout::default()).is_ok(),
            "弱设备direct仍声明同一CSM array和Uniform"
        );
    }
}
