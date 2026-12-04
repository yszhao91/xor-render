var<workgroup> prefix_words: array<u32, 64>;

@compute @workgroup_size(64)
fn scan_words(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let block = group.y * directory.execution.x + group.x;
    if block >= (directory.scan.z + 63u) / 64u { return; }
    let index = block * 64u + lane;
    var original = 0u;
    if index < directory.scan.z { original = directory_scratch[directory.scan.x + index]; }
    prefix_words[lane] = original;
    workgroupBarrier();
    // 有限64路并行scan。读与写之间双barrier，避免同workgroup非确定更新。
    for (var step = 1u; step < 64u; step *= 2u) {
        var preceding = 0u;
        if lane >= step { preceding = prefix_words[lane - step]; }
        workgroupBarrier();
        prefix_words[lane] += preceding;
        workgroupBarrier();
    }
    if index < directory.scan.z { directory_scratch[directory.scan.y + index] = prefix_words[lane] - original; }
    if lane == 63u { directory_scratch[directory.scan.w + block] = prefix_words[63]; }
}

@compute @workgroup_size(64)
fn carry_words(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let index = directory_index(group, lane);
    if index >= directory.scan.z { return; }
    directory_scratch[directory.scan.y + index] += directory_scratch[directory.execution.y + index / 64u];
}
