// 自有64线程分层prefix数学；主producer Args与visible身份完全不改写。
struct DrawCountArgs { index_count: u32, instance_count: u32, first_index: u32, base_vertex: i32, first_instance: u32 }
struct DrawCountParams { counts: vec4<u32>, levels: array<vec4<u32>, 6> }
@group(0) @binding(0) var<storage, read> source_args: array<DrawCountArgs>;
@group(0) @binding(1) var<storage, read> entries: array<vec2<u32>>;
@group(0) @binding(2) var<storage, read> runs: array<vec4<u32>>;
@group(0) @binding(3) var<storage, read_write> prefix: array<u32>;
@group(0) @binding(4) var<storage, read_write> packed_args: array<DrawCountArgs>;
@group(0) @binding(5) var<storage, read_write> draw_counts: array<u32>;
@group(0) @binding(6) var<uniform> params: DrawCountParams;
@group(0) @binding(7) var<uniform> scan_stage: vec4<u32>;
var<workgroup> sums: array<u32, 64>;

fn linear_id(id: vec3<u32>, groups: vec3<u32>) -> u32 { return id.x + id.y * groups.x * 64u; }
fn active_args(args: DrawCountArgs) -> bool { return args.index_count > 0u && args.instance_count > 0u; }

// 尾线程value0也参与所有屏障，不能在扫描前提前return。
fn inclusive_scan(value: u32, local: u32) -> u32 {
    sums[local] = value;
    workgroupBarrier();
    for (var step = 1u; step < 64u; step *= 2u) {
        let index = (local + 1u) * step * 2u - 1u;
        if index < 64u { sums[index] += sums[index - step]; }
        workgroupBarrier();
    }
    if local == 0u { sums[63] = 0u; }
    workgroupBarrier();
    for (var step = 32u; step > 0u; step /= 2u) {
        let index = (local + 1u) * step * 2u - 1u;
        if index < 64u {
            let left = sums[index - step];
            sums[index - step] = sums[index];
            sums[index] += left;
        }
        workgroupBarrier();
    }
    return sums[local] + value;
}

@compute @workgroup_size(64)
fn classify_scan(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(local_invocation_index) local: u32) {
    let i = linear_id(id, groups);
    var value = 0u;
    if i < params.counts.x {
        let source = source_args[params.counts.w * params.counts.z + entries[i].x];
        value = select(0u, 1u, active_args(source));
        // 独立phase清完整max region，之后scatter才写；不能同phase清零别人的目的地址。
        packed_args[params.counts.w * params.counts.x + i] = DrawCountArgs(0u, 0u, 0u, 0, 0u);
    }
    let sum = inclusive_scan(value, local);
    if i < params.counts.x { prefix[i] = sum; }
}

@compute @workgroup_size(64)
fn scan_levels(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(local_invocation_index) local: u32) {
    let index = linear_id(id, groups);
    let src = params.levels[scan_stage.x - 1u];
    let dst = params.levels[scan_stage.x];
    var value = 0u;
    if index < dst.y { value = prefix[src.x + min((index + 1u) * 64u, src.y) - 1u]; }
    let sum = inclusive_scan(value, local);
    if index < dst.y { prefix[dst.x + index] = sum; }
}

fn global_count(end: u32) -> u32 {
    if end == 0u { return 0u; }
    var index = end - 1u;
    var count = prefix[index];
    for (var level = 1u; level < 6u; level += 1u) {
        index /= 64u;
        let info = params.levels[level];
        if info.y == 0u { break; }
        if index % 64u != 0u { count += prefix[info.x + index - 1u]; }
    }
    return count;
}
