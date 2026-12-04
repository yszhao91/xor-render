//! 真实原账本票据构造目录，验证共享表一次计费和生产拓扑；没有伪未来ID。
use super::DirectoryLayout;
use crate::{
    canvas_wgpu::{
        resource_budget::{ResourceBudget, ResourceLease},
        scene::light_clusters::ClusterPlan,
    },
    production::*,
};
use std::sync::Arc;
pub(super) fn ranges(limits: &wgpu::Limits) {
    let p = ClusterPlan::new_depth(limits, 64, 64, 1024, u64::MAX, true).unwrap();
    let d = DirectoryLayout::new(limits, p).unwrap();
    let (budget, light) = ResourceBudget::with_initial(64 * 1024 * 1024, 65536);
    let mut reserve = budget
        .reserve(d.mask_bytes + 160 + d.scratch_bytes + d.uniform_bytes)
        .unwrap();
    let leases = [
        reserve.lease(d.mask_bytes).unwrap(),
        reserve.lease(160).unwrap(),
        reserve.lease(d.scratch_bytes).unwrap(),
        reserve.lease(d.uniform_bytes).unwrap(),
    ];
    let descriptor = |l: &ResourceLease| LocalLightGraphBuffer {
        allocation_id: l.id(),
        capacity_bytes: l.bytes(),
    };
    let v = LocalLightDirectoryGraphView {
        output_slot: 0,
        extent: [64, 64],
        words: 32,
        depth_slices: 32,
        lights: descriptor(&light),
        mask: descriptor(&leases[0]),
        params: descriptor(&leases[1]),
        directory: Some(LocalLightDirectoryGraphRanges {
            bitmap: LocalLightGraphRange {
                offset: 0,
                bytes: u64::from(d.header_first) * 4,
            },
            headers: LocalLightGraphRange {
                offset: u64::from(d.header_first) * 4,
                bytes: u64::from(d.cells) * 16,
            },
            word_ids: LocalLightGraphRange {
                offset: u64::from(d.ids_first) * 4,
                bytes: u64::from(d.ids_capacity) * 4,
            },
            scratch: descriptor(&leases[2]),
            static_uniform: descriptor(&leases[3]),
        }),
    };
    let layout = Arc::new(LocalLightDirectoryGraphLayout::new(vec![v]).unwrap());
    let config = ProductionRendererConfig {
        gpu_local_light_depth: true,
        gpu_local_light_directory: true,
        ..Default::default()
    };
    let graph = CompiledProductionGraph::compile(config)
        .unwrap()
        .with_local_light_directory_resources(config, layout.clone())
        .unwrap();
    assert_eq!(graph.local_light_directory_layout(), &layout);
    for disabled in [
        ProductionRendererConfig {
            gpu_local_light_directory: false,
            ..config
        },
        ProductionRendererConfig {
            gpu_local_light_depth: false,
            ..config
        },
    ] {
        assert!(
            CompiledProductionGraph::compile(disabled)
                .unwrap()
                .with_local_light_directory_resources(disabled, layout.clone())
                .is_err()
        );
    }
    let pos = |p| graph.passes().iter().position(|v| *v == p).unwrap();
    assert!(pos(ProductionPass::LocalLightTiles) < pos(ProductionPass::LocalLightClusterCount));
    assert!(
        pos(ProductionPass::LocalLightClusterCount) < pos(ProductionPass::LocalLightClusterScan)
    );
    assert!(
        pos(ProductionPass::LocalLightClusterScan) < pos(ProductionPass::LocalLightClusterScatter)
    );
    assert!(pos(ProductionPass::LocalLightClusterScatter) < pos(ProductionPass::HdrForward));
    let mut alias = v;
    alias.output_slot = 1;
    assert!(
        LocalLightDirectoryGraphLayout::new(vec![v, alias]).is_err(),
        "逐view可写owner不能别名"
    );
    let mut invalid = v;
    invalid.directory.as_mut().unwrap().word_ids.offset += 4;
    assert!(LocalLightDirectoryGraphLayout::new(vec![invalid]).is_err());
    invalid = v;
    invalid.extent = [u32::MAX, u32::MAX];
    assert!(LocalLightDirectoryGraphLayout::new(vec![invalid]).is_err());
    let used = budget.used_bytes();
    assert_eq!(
        used,
        65536 + leases.iter().map(ResourceLease::bytes).sum::<u64>()
    );
    drop((layout, graph, leases, reserve, light));
    assert_eq!(budget.used_bytes(), 0);
}
