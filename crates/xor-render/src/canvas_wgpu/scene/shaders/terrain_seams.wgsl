// coarse侧加入finer源边点；Main/Surface只读原selected，不存在第二cut。
@compute @workgroup_size(64)
fn terrain_seams(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let index = terrain_index(id, groups); let count = arrayLength(&terrain_patches);
    if index >= count { return; }
    let base = terrain_params.counts.z * count; let terrain_patch = terrain_patches[index];
    let level = terrain_input[base + index]; var mask = 0u;
    for (var edge = 0u; edge < 4u; edge += 1u) {
        let neighbor = terrain_patch.neighbors[edge];
        if neighbor < count && terrain_input[base + neighbor] < level { mask |= 1u << edge; }
    }
    let destination = terrain_params.counts.z * terrain_params.source_counts.x + terrain_patch.source.x;
    if destination < arrayLength(&terrain_selected) {
        terrain_selected[destination] = select(level * 16u + mask, 0u, level == 0u);
    }
}
