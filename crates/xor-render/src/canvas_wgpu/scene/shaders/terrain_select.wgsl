// 先写fine；任何未知/近面/屏幕外/不支持材质/精准ID都不猜粗层。
@compute @workgroup_size(64)
fn terrain_select(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let index = terrain_index(id, groups);
    let count = arrayLength(&terrain_patches);
    if index >= count { return; }
    let destination = terrain_params.counts.z * count + index;
    if destination >= arrayLength(&terrain_output) { return; }
    terrain_output[destination] = 0u;
    let terrain_patch = terrain_patches[index];
    let draw = terrain_patch.source.x;
    if (terrain_params.source_counts.w & 2u) != 0u || draw >= arrayLength(&terrain_refs)
        || draw >= arrayLength(&terrain_sources) { return; }
    let reference = terrain_refs[draw];
    if reference.x >= arrayLength(&terrain_models) || reference.x >= arrayLength(&terrain_metadata) { return; }
    let info = terrain_metadata[reference.x];
    if !object_meta_valid(info, reference) || !main_visible(info.layer_data.x, info.layer_data.z, terrain_params.source_counts.z)
        || (info.identity.w != 0u && (terrain_params.source_counts.w & 1u) == 0u) { return; }
    let source = terrain_sources[draw];
    if source.levels.w != 1u || source.levels.z != 1u { return; }
    let metric = lod_metric(terrain_models[reference.x].model, terrain_params.view_projection, source.local_min.xyz, source.local_max.xyz);
    // 可见性只要求齐次包围区间可靠。整个盒在眼后、近面前或远面外时，
    // 透视误差公式不可用，仍可证明不可见。不能等选层条件通过才做此判断。
    if (terrain_params.source_counts.w & 4u) != 0u {
        for (var axis = 0u; axis < 4u; axis += 1u) {
            if metric.clip[axis].valid == 0u { return; }
        }
        let w = metric.clip[3].hi;
        let z = metric.clip[2];
        let pad = (1.0 + abs(w) + max(abs(z.lo), abs(z.hi))) * 0.00002;
        var hidden = w < -pad || z.hi < -pad || z.lo > w + pad;
        let jitter = select(vec2f(0.0), vec2f(0.5) / terrain_params.viewport.xy,
                            terrain_params.levels[1].w == 1u);
        let limit = vec2f(max(0.0, w)) * (vec2f(1.0) + jitter) + vec2f(pad);
        for (var axis = 0u; axis < 2u; axis += 1u) {
            hidden = hidden || metric.clip[axis].lo > limit[axis] || metric.clip[axis].hi < -limit[axis];
        }
        if hidden {
            // 高位只影响可见性，低位仍是原来的精细层，邻块接缝保持原结果。
            terrain_output[destination] = 0x80000000u;
            return;
        }
    }
    if metric.valid == 0u { return; }
    for (var axis = 0u; axis < 2u; axis += 1u) {
        if metric.clip[axis].lo > metric.clip[3].hi || metric.clip[axis].hi < -metric.clip[3].hi { return; }
    }
    let projection = lod_projection(metric, vec4<f32>(terrain_params.viewport.xy, terrain_patch.policy.zz));
    var level = 0u;
    for (var candidate = 1u; candidate <= terrain_patch.source.w; candidate += 1u) {
        let row = terrain_patch.ranges.z + candidate * 16u;
        if row >= arrayLength(&terrain_errors) || !lod_error_gates(projection, terrain_errors[row].x).x { break; }
        level = candidate;
    }
    terrain_output[destination] = level;
}
