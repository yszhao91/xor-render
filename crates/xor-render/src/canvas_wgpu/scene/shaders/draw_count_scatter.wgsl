// stable过滤原五word indexed Args，不重算几何地址或visible实例基址。
@compute @workgroup_size(64)
fn scatter_arguments(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = linear_id(id, groups);
    if i >= params.counts.x { return; }
    let entry = entries[i];
    let run = runs[entry.y];
    let before = global_count(run.x);
    if i == run.x {
        // 即使本chunk全部为0也覆盖Count，绝不复用上一个frame的非零结果。
        draw_counts[params.counts.w * params.counts.y + entry.y] = global_count(run.y) - before;
    }
    let source = source_args[params.counts.w * params.counts.z + entry.x];
    if !active_args(source) { return; }
    let relative = global_count(i + 1u) - before - 1u;
    packed_args[params.counts.w * params.counts.x + run.x + relative] = source;
}
