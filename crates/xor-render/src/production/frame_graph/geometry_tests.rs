//! 图容量来源为实际获准descriptor；纯CPU图检查不替代真实页绑定验收。
use super::*;
use crate::{AccessMode, ResourceType};
use std::sync::Arc;

fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        shadow_quality: crate::production::ShadowQuality::Low,
        ..Default::default()
    }
}

#[test]
fn imported_actual_pages_have_per_buffer_size_and_conservative_raster_reads() {
    let pages = [
        GeometryGraphPage {
            vertices: 512,
            indices: 256,
        },
        GeometryGraphPage {
            vertices: 1024,
            indices: 512,
        },
    ];
    let occlusion = OcclusionGraphState::Render {
        seed_nonempty: true,
        view_count: 2,
    };
    let (graph, _) = assembly::build_with_geometry(
        config(),
        EnvironmentGraphState::Legacy,
        None,
        occlusion,
        MeshLodGraphState::Disabled,
        &pages,
    );
    for (slot, page) in pages.iter().enumerate() {
        for (role, bytes) in [("vertices", page.vertices), ("indices", page.indices)] {
            let name = format!("scene_geometry_page_{slot}_{role}");
            let resource = graph.resources().find(|r| r.name == name).unwrap();
            assert_eq!(resource.resource_type, ResourceType::Buffer);
            assert_eq!(resource.size, Some(bytes));
            assert!(!resource.transient);
            for kind in [
                ProductionPass::HdrForward,
                ProductionPass::ShadowMap,
                ProductionPass::OccluderDepth,
            ] {
                let pass = graph
                    .passes()
                    .find(|p| p.name == format!("{kind:?}"))
                    .unwrap();
                assert!(pass.inputs.contains(&(resource.id, AccessMode::Read)));
            }
            assert!(
                graph
                    .passes()
                    .all(|pass| !pass.outputs.iter().any(|(id, _)| *id == resource.id)),
                "FrameUploads Copy在图前完成，不造资源未写的Upload Pass"
            );
        }
    }
    assert!(!graph
        .resources()
        .any(|r| matches!(r.name.as_str(), "scene_vertices" | "scene_indices")));
    assert!(graph.topological_sort().is_ok());
}

#[test]
fn empty_seed_clear_does_not_read_pages_and_geometry_layout_validation_is_pure() {
    let pages: Arc<[GeometryGraphPage]> = Arc::from([GeometryGraphPage {
        vertices: 4,
        indices: 4,
    }]);
    let state = OcclusionGraphState::Render {
        seed_nonempty: false,
        view_count: 1,
    };
    let (graph, _) = assembly::build_with_geometry(
        config(),
        EnvironmentGraphState::Legacy,
        None,
        state,
        MeshLodGraphState::Disabled,
        &pages,
    );
    let depth = graph.passes().find(|p| p.name == "OccluderDepth").unwrap();
    assert!(depth.inputs.is_empty());
    let compiled = CompiledProductionGraph::compile_with_geometry(
        config(),
        EnvironmentGraphState::Legacy,
        state,
        MeshLodGraphState::Disabled,
        pages.clone(),
    )
    .unwrap();
    assert!(Arc::ptr_eq(compiled.geometry_layout(), &pages));
    for invalid in [
        GeometryGraphPage {
            vertices: 3,
            indices: 4,
        },
        GeometryGraphPage {
            vertices: 64,
            indices: 7,
        },
    ] {
        assert!(CompiledProductionGraph::compile_with_geometry(
            config(),
            EnvironmentGraphState::Legacy,
            state,
            MeshLodGraphState::Disabled,
            Arc::from([invalid])
        )
        .is_err());
    }
}
