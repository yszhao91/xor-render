//! 原Args、Count压缩命令和辅助producer必须复用同一图资源身份。
use super::*;
use crate::production::frame_graph::*;
use crate::{production::ProductionRendererConfig, AccessMode};

fn count(source: DrawCountGraphSource) -> DrawCountGraphLayout {
    use DrawCountGraphUsage as U;
    DrawCountGraphLayout {
        source: Some(source),
        source_args: Some(DrawCountGraphBuffer {
            allocation_id: 1,
            logical_bytes: 2560,
            usage: U::StorageIndirect,
        }),
        buffers: [32, 16, 16, 1280, 64, 4096, 256]
            .into_iter()
            .zip([
                U::Storage,
                U::Storage,
                U::Storage,
                U::StorageIndirect,
                U::StorageIndirect,
                U::Uniform,
                U::Uniform,
            ])
            .enumerate()
            .map(|(i, (logical_bytes, usage))| DrawCountGraphBuffer {
                allocation_id: i as u64 + 2,
                logical_bytes,
                usage,
            })
            .collect(),
        active_view_mask: 1,
        entries: 4,
        runs: 1,
        source_bins: 4,
        source_depth_bytes: 0,
        maximum_commands: 4,
        params_stride: 256,
        stage_stride: 256,
    }
}

#[test]
fn surface_reads_same_packed_and_count_versions_for_visibility_and_lod_routes() {
    for (source, lod, spatial, producer) in [
        (
            DrawCountGraphSource::Visibility,
            MeshLodGraphState::Disabled,
            false,
            ProductionPass::GpuVisibility,
        ),
        (
            DrawCountGraphSource::Visibility,
            MeshLodGraphState::Disabled,
            true,
            ProductionPass::GpuVisibility,
        ),
        (
            DrawCountGraphSource::MeshLod,
            MeshLodGraphState::Render,
            false,
            ProductionPass::GpuMeshLod,
        ),
    ] {
        let config = ProductionRendererConfig {
            gpu_multi_draw: true,
            gpu_spatial_visibility: spatial,
            ..Default::default()
        };
        let count = count(source);
        count.validate(config, lod).unwrap();
        let requested = CanvasAuxiliaryOutputs {
            object_id: true,
            ..Default::default()
        };
        let tex = |allocation_id, format: AuxiliaryGraphFormat| AuxiliaryGraphTexture {
            allocation_id,
            logical_bytes: format.bytes_per_pixel() * 32 * 32,
            format,
        };
        let layout = AuxiliaryGraphLayout::new(
            vec![AuxiliaryGraphView {
                output_slot: 0,
                view_id: "count-view".into(),
                extent: [32, 32],
                rect: PhysicalCanvasRect::new(0, 0, 32, 32),
                requested,
                source_sample_count: 1,
                source_predicted_previous_depth: None,
                predicted_previous_depth: None,
                source_depth: tex(100, AuxiliaryGraphFormat::Depth32Float),
                source_normal_roughness: None,
                source_object_id: Some(tex(101, AuxiliaryGraphFormat::Rg16Uint)),
                depth: None,
                normal_roughness: None,
                object_id: Some(tex(102, AuxiliaryGraphFormat::R32Uint)),
                source_motion_vectors: None,
                motion_vectors: None,
            }],
            Some(AuxiliaryGraphBuffer {
                allocation_id: 103,
                logical_bytes: 16,
                usage: AuxiliaryGraphBufferUsage::Storage,
            }),
        )
        .unwrap();
        let (graph, mapped) = super::super::assembly::scene::build_with_auxiliary_resources(
            config,
            EnvironmentGraphState::Legacy,
            None,
            OcclusionGraphState::Disabled,
            lod,
            &[],
            &[],
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &count,
            &layout,
        );
        super::access::validate_postconditions(&graph, &mapped, &layout).unwrap();
        let pass = |kind| {
            graph
                .get_pass(mapped.iter().find(|(_, p)| *p == kind).unwrap().0)
                .unwrap()
        };
        let pack = pass(ProductionPass::GpuDrawCount);
        let select = pass(producer);
        for name in ["packed", "counts"] {
            let id = graph
                .resources()
                .find(|r| {
                    r.name
                        == format!(
                            "draw_count_{source:?}_{name}_{}",
                            if name == "packed" { 5 } else { 6 }
                        )
                })
                .unwrap()
                .id;
            assert!(pack.outputs.contains(&(id, AccessMode::Write)));
            assert!(pass(ProductionPass::HdrForward)
                .inputs
                .contains(&(id, AccessMode::Read)));
            assert!(pass(ProductionPass::ScreenSurface)
                .inputs
                .contains(&(id, AccessMode::Read)));
        }
        let args = graph
            .resources()
            .find(|r| r.name == format!("draw_count_{source:?}_source_args_1"))
            .unwrap()
            .id;
        assert!(select.outputs.contains(&(args, AccessMode::Write)));
        assert!(pack.inputs.contains(&(args, AccessMode::Read)));
        let sorted = graph.topological_sort().unwrap();
        let index = |kind| sorted.iter().position(|id| *id == pass(kind).id).unwrap();
        assert!(index(producer) < index(ProductionPass::GpuDrawCount));
        assert!(index(ProductionPass::GpuDrawCount) < index(ProductionPass::ScreenSurface));
        assert!(index(ProductionPass::ScreenSurface) < index(ProductionPass::ScreenSurfaceResolve));
    }
}
