// 同时ping-pong只细化；最多最大LOD轮，任何更远传播不能降低[0,L]内的级别。
@compute @workgroup_size(64)
fn terrain_relax(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let index = terrain_index(id, groups); let count = arrayLength(&terrain_patches);
    if index >= count { return; }
    let base = terrain_params.counts.z * count;
    let entry = terrain_input[base + index];
    var level = entry & 0x7fffffffu;
    let terrain_patch = terrain_patches[index];
    for (var edge = 0u; edge < 4u; edge += 1u) {
        let neighbor = terrain_patch.neighbors[edge];
        if neighbor < count { level = min(level, (terrain_input[base + neighbor] & 0x7fffffffu) + 1u); }
    }
    terrain_output[base + index] = level | (entry & 0x80000000u);
}
