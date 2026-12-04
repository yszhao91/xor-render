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
