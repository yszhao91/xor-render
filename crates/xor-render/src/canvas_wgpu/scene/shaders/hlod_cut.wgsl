// Bin32目录尾追加HLOD记录；原Params176/224与ObjectMeta32没有扩大。
// record前4词=parent+1/selected views/eligible views/版本1，尾4词必须为0。
fn hlod_main_visible(role: u32) -> bool {
    let proxy = (role & 0x80000000u) != 0u;
    var group = role & 65535u;
    if group == 0u { return !proxy; }
    var selected = false;
    var ancestor_selected = false;
    var own = true;
    let view = 1u << params.counts.z;
    for (var depth = 0u; depth < 32u; depth += 1u) {
        let index = HLOD_FIRST_RECORD + group - 1u;
        if index < HLOD_FIRST_RECORD || index >= arrayLength(&bins) { return !proxy; }
        let record = bins[index];
        if record.index_count != 1u || any(record.HLOD_RESERVED != vec4<u32>(0u)) || ((record.end | record.first_index) & 0xffff0000u) != 0u || (record.end & ~record.first_index) != 0u { return !proxy; }
        let chosen = (record.end & record.first_index & view) != 0u;
        if own { selected = chosen; } else { ancestor_selected = ancestor_selected || chosen; }
        if record.first == 0u {
            return select(!selected && !ancestor_selected, selected && !ancestor_selected, proxy);
        }
        if record.first > 4096u { return !proxy; }
        group = record.first;
        own = false;
    }
    // 结构无法证明时fine保留；不能用截断祖先遍历错删原件。
    return !proxy;
}
