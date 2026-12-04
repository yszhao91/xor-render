//! 真实静态边界的独立f64端点/三条实际Shader和联合图合同，不冒充GPU消费者证据。
use super::super::{bounds::SceneBounds, mesh::PrimitiveMeshes, visibility};
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use crate::production::{
    CompiledProductionGraph, EnvironmentGraphState, MeshLodGraphState, OcclusionGraphState,
    OcclusionQueryGraphLayout, OcclusionQueryGraphTexture, OcclusionQueryGraphUniform,
    OcclusionQueryGraphView,
};
use crate::production::{ProductionPass as P, ProductionRendererConfig};
use std::{collections::HashMap, sync::Arc};
#[test]
fn e85_current_hzb_query_numeric_sources_shader_and_joint_graph_contract() {
    assert_eq!(std::mem::size_of::<super::params::QueryParams>(), 96);
    assert!(!ProductionRendererConfig::default().gpu_occlusion_culling);
    let primitives = PrimitiveMeshes::new();
    for sample in 0..256 {
        let mut object = CanvasSceneObject::new("static-certified", CanvasSceneShape::Cube);
        object.position = [sample as f32 * 1537.25, -0.25 * sample as f32, 123.125];
        object.rotation_degrees = [sample as f32 * 1.37, 13.0, 71.0];
        object.scale = [if sample % 2 == 0 { -0.03 } else { 13.25 }, 0.000001, 1.37];
        let matrix = crate::canvas_wgpu::object_transform(&object);
        let c = [
            matrix.x_axis.to_array(),
            matrix.y_axis.to_array(),
            matrix.z_axis.to_array(),
            matrix.w_axis.to_array(),
        ];
        let scene = CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        };
        let bounds = SceneBounds::build(&scene, &primitives, &HashMap::new()).unwrap();
        let bound = bounds.world_records().next().unwrap().2.unwrap();
        let error = f64::from(bound.occlusion_padding.unwrap());
        assert!(error.is_finite() && error > 0.0);
        for vertex in &primitives.get(CanvasSceneShape::Cube).0 {
            for (axis, translation) in c[3][..3].iter().enumerate() {
                let exact = (0..3)
                    .map(|j| f64::from(c[j][axis]) * f64::from(vertex.position[j]))
                    .sum::<f64>()
                    + f64::from(*translation);
                assert!(
                    exact >= f64::from(bound.minimum[axis]) - error
                        && exact <= f64::from(bound.maximum[axis]) + error,
                    "sample{sample} axis{axis}独立f64端点"
                );
            }
        }
    }
    for source in [
        visibility::shader_source::source_with_occlusion(false, true),
        visibility::shader_source::source_with_occlusion(true, true),
        visibility::lod::shader_source::count_with_occlusion(true),
        visibility::shader_source::source(false),
    ] {
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
    let texture = OcclusionQueryGraphTexture {
        allocation_id: 11,
        logical_bytes: 4 * (9 * 7 + 4 * 3 + 2 + 1),
        extent: [9, 7],
        mip_count: 4,
    };
    let view = OcclusionQueryGraphView {
        output_slot: 3,
        producer_ordinal: 0,
        rect: [1, 1, 7, 5],
        source: texture,
    };
    let uniform = OcclusionQueryGraphUniform {
        allocation_id: 12,
        logical_bytes: 16 * 256,
        stride: 256,
    };
    let layout = Arc::new(OcclusionQueryGraphLayout::new(vec![view], uniform).unwrap());
    for mutation in 0..5 {
        let mut v = view;
        let mut u = uniform;
        match mutation {
            0 => v.source.logical_bytes -= 4,
            1 => v.source.mip_count += 1,
            2 => v.rect[2] = u32::MAX,
            3 => u.logical_bytes -= 1,
            4 => u.allocation_id = 11,
            _ => unreachable!(),
        }
        assert!(OcclusionQueryGraphLayout::new(vec![v], u).is_err());
    }
    for lod in [MeshLodGraphState::Disabled, MeshLodGraphState::Render] {
        let config = ProductionRendererConfig {
            gpu_visibility: true,
            gpu_mesh_lod: lod == MeshLodGraphState::Render,
            gpu_occlusion_producer: true,
            gpu_occlusion_culling: true,
            ..Default::default()
        };
        let graph = CompiledProductionGraph::compile_with_environment_and_occlusion_and_lod(
            config,
            EnvironmentGraphState::Legacy,
            OcclusionGraphState::Render {
                seed_nonempty: true,
                view_count: 1,
            },
            lod,
        )
        .unwrap()
        .with_occlusion_queries(config, layout.clone())
        .unwrap();
        let position = |p| graph.passes().iter().position(|k| *k == p).unwrap();
        assert!(position(P::SeedSelection) < position(P::OccluderDepth));
        assert!(position(P::OccluderDepth) < position(P::HzbBuild));
        if lod == MeshLodGraphState::Render {
            assert!(position(P::HzbBuild) < position(P::GpuMeshLod));
            // 独立LOD没有普通GpuVisibility Pass，也必须读取本帧producer。
            assert!(!graph.passes().contains(&P::GpuVisibility));
        } else {
            assert!(position(P::HzbBuild) < position(P::GpuVisibility));
        }
        assert_eq!(graph.occlusion_query_layout(), &layout);
    }
}
