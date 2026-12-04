// 每cell全量统计非空word，未申请/未完整容纳时保持Dense，不截灯。
@compute @workgroup_size(64)
fn count_words(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let cell = directory_index(group, lane);
    if cell >= directory.grid.z { return; }
    var count = 0u;
    for (var word = 0u; word < directory.grid.y; word += 1u) {
        count += select(0u, 1u, cell_word(cell, word) != 0u);
    }
    let sparse = count > 0u && count <= directory.output.w;
    directory_scratch[directory.scan.x + cell] = select(0u, count, sparse);
    let header = directory.output.x + cell * 4u;
    directory_mask[header] = 0u;
    directory_mask[header + 1u] = 0u;
    directory_mask[header + 2u] = select(0u, 2u, count == 0u);
    directory_mask[header + 3u] = 0u;
}

@compute @workgroup_size(64)
fn scatter_words(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let cell = directory_index(group, lane);
    if cell >= directory.grid.z { return; }
    let count = directory_scratch[directory.scan.x + cell];
    if count == 0u { return; }
    let offset = directory_scratch[directory.scan.y + cell];
    // CPU已证明最坏sum不会u32 wrap；先差值验证完整容量，永不部分写入。
    if offset > directory.output.z || count > directory.output.z - offset { return; }
    var rank = 0u;
    for (var word = 0u; word < directory.grid.y; word += 1u) {
        if cell_word(cell, word) != 0u {
            directory_mask[directory.output.y + offset + rank] = word;
            rank += 1u;
        }
    }
    let header = directory.output.x + cell * 4u;
    directory_mask[header] = offset;
    directory_mask[header + 1u] = count;
    directory_mask[header + 2u] = 1u;
}
