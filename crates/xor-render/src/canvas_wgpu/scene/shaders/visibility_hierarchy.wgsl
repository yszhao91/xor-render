// 空间 BVH 森林；每个任务的原引用范围互不重叠，局部栈不需要全局原子追加。
@group(0) @binding(9) var<storage, read> hierarchy: array<u32>;
fn spatial_vec(word: u32) -> vec4<f32> {
    return bitcast<vec4<f32>>(vec4<u32>(hierarchy[word], hierarchy[word + 1u],
        hierarchy[word + 2u], hierarchy[word + 3u]));
}
fn spatial_visible(node: u32) -> bool {
    let word = 8u + node * 12u;
    let minimum = spatial_vec(word);
    let maximum = spatial_vec(word + 4u);
    let bound = Bounds(vec4<f32>(minimum.xyz * 0.5 + maximum.xyz * 0.5, minimum.w),
        vec4<f32>(maximum.xyz * 0.5 - minimum.xyz * 0.5, 0.0));
    return in_frustum(bound) && view_distance_visible(bound);
}

@compute @workgroup_size(64)
fn traverse_hierarchy(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let task = linear_id(id, groups);
    var root_ordinal = task;
    if hierarchy[6] != 0u {
        // 独立本帧任务尾，未选根不会触及本帧flags；默认Word6=0保留原路径。
        let row = hierarchy[6] + params.counts.z * (hierarchy[3] + 1u);
        if task >= hierarchy[row] { return; }
        root_ordinal = hierarchy[row + 1u + task];
    }
    if root_ordinal >= hierarchy[3] { return; }
    let root = hierarchy[hierarchy[4] + root_ordinal];
    let root_word = 8u + root * 12u;
    let first = hierarchy[root_word + 10u];
    let end = hierarchy[root_word + 11u];
    var stack: array<u32, 8>;
    stack[0] = root;
    var pending = 1u;
    var node_visits = 0u;
    var leaves = 0u;
    var candidates = 0u;
    var overflow = 0u;
    loop {
        if pending == 0u { break; }
        if node_visits >= 32u { overflow = 1u; break; }
        pending -= 1u;
        let node = stack[pending];
        if node >= hierarchy[0] { overflow = 1u; break; }
        let word = 8u + node * 12u;
        let node_first = hierarchy[word + 10u];
        let node_end = hierarchy[word + 11u];
        if node_first < first || node_end > end || node_first > node_end {
            overflow = 1u; break;
        }
        node_visits += 1u;
        if node_first == node_end || !spatial_visible(node) { continue; }
        let left = hierarchy[word + 8u];
        if left == 0xffffffffu {
            leaves += 1u;
            for (var item = node_first; item < node_end; item += 1u) {
                let draw = hierarchy[hierarchy[5] + item];
                if draw < params.counts.x { prefix[draw] = visibility_flag(draw); candidates += 1u; }
            }
        } else {
            if pending + 2u > 8u { overflow = 1u; break; }
            stack[pending] = left;
            stack[pending + 1u] = hierarchy[word + 9u];
            pending += 2u;
        }
    }
    if overflow != 0u {
        // 异常只退回本根的来源集合；与其它任务仍不重叠，不漏绘或越界追加。
        for (var item = first; item < end; item += 1u) {
            let draw = hierarchy[hierarchy[5] + item];
            if draw < params.counts.x { prefix[draw] = visibility_flag(draw); candidates += 1u; }
        }
    }
    let stats = hierarchy[7] + (params.counts.z * hierarchy[3] + root_ordinal) * 4u;
    prefix[stats] = node_visits;
    prefix[stats + 1u] = leaves;
    prefix[stats + 2u] = candidates;
    prefix[stats + 3u] = overflow;
}

@compute @workgroup_size(64)
fn scan_flags(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(local_invocation_index) local: u32) {
    let draw = linear_id(id, groups);
    var flag = 0u;
    if draw < params.counts.x { flag = prefix[draw]; }
    let sum = inclusive_scan(flag, local);
    if draw < params.counts.x { prefix[draw] = sum; }
}
