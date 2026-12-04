use super::super::ProductionPass as Pass;
use super::*;
fn layout() -> ComputeGraphLayout {
    ComputeGraphLayout {
        buffers: vec![ComputeGraphBuffer {
            resource: ComputeGraphResource { id: 1, bytes: 16 },
            upload: ComputeGraphResource { id: 2, bytes: 16 },
            read: true,
            write: true,
        }],
        readback: Some(ComputeGraphResource { id: 3, bytes: 4 }),
        textures: vec![],
        texture_copies: vec![],
        copies: vec![ComputeGraphCopy {
            source: 1,
            source_offset: 4,
            size: 4,
            target_offset: 0,
        }],
    }
}
#[test]
fn genuine_copy_compute_readback_follow_original_topological_order() {
    let graph = CompiledProductionGraph::compile_compute(layout()).unwrap();
    assert_eq!(
        graph.passes(),
        [
            Pass::AuthorComputeUpload,
            Pass::AuthorCompute,
            Pass::AuthorComputeReadback
        ]
    );
    assert_eq!(graph.compute_layout(), &layout());
}
#[test]
fn no_resource_kernel_does_not_forge_hdr_or_upload_passes() {
    let graph = CompiledProductionGraph::compile_compute(ComputeGraphLayout::default()).unwrap();
    assert_eq!(graph.passes(), [Pass::AuthorCompute]);
}
#[test]
fn forged_owner_alias_unpaid_capacity_and_out_of_bounds_copy_are_rejected() {
    let mut bad = layout();
    bad.readback.as_mut().unwrap().id = 1;
    assert!(CompiledProductionGraph::compile_compute(bad).is_err());
    let mut bad = layout();
    bad.buffers[0].upload.bytes = 4;
    assert!(CompiledProductionGraph::compile_compute(bad).is_err());
    let mut bad = layout();
    bad.copies[0].source_offset = u64::MAX;
    assert!(CompiledProductionGraph::compile_compute(bad).is_err());
    let mut bad = layout();
    bad.copies[0].target_offset = 4;
    assert!(CompiledProductionGraph::compile_compute(bad).is_err());
}
