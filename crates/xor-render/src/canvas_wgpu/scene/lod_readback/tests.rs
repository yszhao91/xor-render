//! GPU 参数解码的独立索引与实例计数合同。
use super::*;

#[test]
fn counts_actual_indexed_instances_and_maps_selected_by_logical_source() {
    let args = [[12u32, 2, 0, 10, 7], [6, 0, 9, 8, 3], [3, 1, 11, 7, 0]];
    let selected = [0x8000_0011u32, 9, 32];
    let patch = |source| TerrainPatchGpu {
        source: [source, 0, 2, 2],
        ..Default::default()
    };
    let read = |patches: &[TerrainPatchGpu]| {
        summarize(
            bytemuck::bytes_of(&args),
            bytemuck::bytes_of(&selected),
            patches,
        )
    };
    let stats = read(&[patch(2), patch(0)]).unwrap();
    assert_eq!(stats.triangle_argument_slots, 3);
    assert_eq!(stats.nonempty_triangle_commands, 2);
    assert_eq!(stats.instanced_triangle_indices, 27);
    assert_eq!(stats.instanced_triangles, 9);
    assert_eq!(stats.indexed_instances, 3);
    assert_eq!(stats.peak_instances_per_command, 2);
    assert_eq!(stats.multi_instance_commands, 1);
    assert_eq!(stats.terrain_outside, 1);
    assert_eq!(stats.terrain_patches_by_level, [0, 1, 1]);
    assert_eq!(stats.terrain_patches_by_seam_mask[..2], [1, 1]);
    assert!(read(&[patch(3)]).is_err());
}
