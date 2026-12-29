//! 图合同验证真实Count必须位于原Args producer和HDR消费之间。
use super::*;
use crate::production::{
    CompiledProductionGraph, EnvironmentGraphState, MeshLodGraphState, OcclusionGraphState,
    ProductionPass, ProductionRendererConfig,
};
use std::sync::Arc;

fn layout(source: DrawCountGraphSource) -> DrawCountGraphLayout {
    use DrawCountGraphUsage as U;
    let sizes = [32, 16, 16, 1280, 64, 4096, 256];
    let usages = [
        U::Storage,
        U::Storage,
        U::Storage,
        U::StorageIndirect,
        U::StorageIndirect,
        U::Uniform,
        U::Uniform,
    ];
    DrawCountGraphLayout {
        source: Some(source),
        source_args: Some(DrawCountGraphBuffer {
            allocation_id: 1,
            logical_bytes: 2560,
            usage: U::StorageIndirect,
        }),
        buffers: sizes
            .into_iter()
            .zip(usages)
            .enumerate()
            .map(|(i, (bytes, usage))| DrawCountGraphBuffer {
                allocation_id: i as u64 + 2,
                logical_bytes: bytes,
                usage,
            })
            .collect(),
        active_view_mask: 3,
        entries: 4,
        runs: 1,
        source_bins: 4,
        source_depth_bytes: 0,
        maximum_commands: 4,
        params_stride: 256,
        stage_stride: 256,
    }
}

fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: true,
        gpu_multi_draw: true,
        ..Default::default()
    }
}

#[test]
fn draw_count_graph_orders_both_actual_producers_before_count_and_hdr() {
    for (source, lod, producer) in [
        (
            DrawCountGraphSource::Visibility,
            MeshLodGraphState::Disabled,
            ProductionPass::GpuVisibility,
        ),
        (
            DrawCountGraphSource::MeshLod,
            MeshLodGraphState::Render,
            ProductionPass::GpuMeshLod,
        ),
    ] {
        let graph = CompiledProductionGraph::compile_with_draw_count_resources(
            config(),
            EnvironmentGraphState::Legacy,
            None,
            OcclusionGraphState::Disabled,
            lod,
            Arc::from([]),
            Arc::from([]),
            Arc::default(),
            Arc::default(),
            Arc::default(),
            Arc::new(layout(source)),
        )
        .expect("同资源Args Write→Count Read必须形成有效图");
        let index = |pass| graph.passes().iter().position(|p| *p == pass).unwrap();
        assert!(index(producer) < index(ProductionPass::GpuDrawCount));
        assert!(index(ProductionPass::GpuDrawCount) < index(ProductionPass::HdrForward));
        assert_eq!(graph.draw_count_layout().active_view_mask, 3);
    }
}

#[test]
fn draw_count_graph_rejects_unpaired_roles_and_disabled_payloads() {
    let good = layout(DrawCountGraphSource::Visibility);
    let invalid: Vec<DrawCountGraphLayout> = (0..8)
        .map(|case| {
            let mut value = good.clone();
            match case {
                0 => value.source = None,
                1 => value.buffers[3].allocation_id = 1,
                2 => value.buffers[4].usage = DrawCountGraphUsage::Storage,
                3 => value.source_args.as_mut().unwrap().logical_bytes -= 20,
                4 => value.active_view_mask = 1 << 16,
                5 => value.maximum_commands = 1,
                6 => {
                    value.buffers.pop();
                }
                7 => value.source = Some(DrawCountGraphSource::MeshLod),
                _ => unreachable!(),
            }
            value
        })
        .collect();
    for value in invalid {
        assert!(value
            .validate(config(), MeshLodGraphState::Disabled)
            .is_err());
    }
    assert!(good
        .validate(
            ProductionRendererConfig::default(),
            MeshLodGraphState::Disabled
        )
        .is_err());
    assert!(DrawCountGraphLayout::default()
        .validate(config(), MeshLodGraphState::Disabled)
        .is_ok());
}

#[test]
fn clustered_prefix_requires_exact_tail_size_and_rejects_lod_or_out_of_range() {
    let run = DrawCountGraphLayout::DEPTH_RUN_BYTES;
    let mut graph = layout(DrawCountGraphSource::Visibility);
    let verify = |v: &DrawCountGraphLayout| v.validate(config(), MeshLodGraphState::Disabled);
    let base = graph.source_args.as_ref().unwrap().logical_bytes;
    graph.source_depth_bytes = run;
    assert!(verify(&graph).is_err());
    graph.source_args.as_mut().unwrap().logical_bytes = base + run;
    verify(&graph).unwrap();
    for size in [run - 20, 5 * run, u64::MAX] {
        graph.source_depth_bytes = size;
        graph.source_args.as_mut().unwrap().logical_bytes = base.saturating_add(size);
        assert!(verify(&graph).is_err());
    }
    graph.source = Some(DrawCountGraphSource::MeshLod);
    graph.source_depth_bytes = run;
    graph.source_args.as_mut().unwrap().logical_bytes = base + run;
    assert!(graph.validate(config(), MeshLodGraphState::Render).is_err());
}
