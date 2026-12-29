// 候选域Count/Scan/Scatter，visible始终存原source draw；仅参数地址模式可专门化。
override GLOBAL_FIRST_INSTANCE: bool = false;
struct Bounds { center: vec4<f32>, extent: vec4<f32> }
struct Bin { first: u32, end: u32, first_index: u32, index_count: u32, route: vec4<u32> }
struct Args { index_count: u32, count: u32, first_index: u32, base_vertex: i32, first_instance: u32 }
struct Params { view_projection: mat4x4<f32>, counts: vec4<u32>, levels: array<vec4<u32>, 6>,
    source_counts: vec4<u32>, viewport: vec4<f32>, history: vec4<u32> }
@group(0) @binding(0) var<storage, read> bounds: array<Bounds>;
@group(0) @binding(1) var<storage, read> references: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> metadata: array<ObjectMeta>;
@group(0) @binding(3) var<storage, read> bins: array<Bin>;
@group(0) @binding(4) var<storage, read_write> visible: array<u32>;
@group(0) @binding(5) var<storage, read_write> args: array<Args>;
@group(0) @binding(6) var<storage, read_write> prefix: array<u32>;
@group(0) @binding(7) var<storage, read> selected: array<u32>;
@group(0) @binding(8) var<uniform> params: Params;
@group(0) @binding(9) var<uniform> scan_stage: vec4<u32>;
var<workgroup> sums: array<u32, 64>;

fn linear_id(id: vec3<u32>, groups: vec3<u32>) -> u32 { return id.x + id.y * groups.x * 64u; }
fn candidate_bin(draw: u32) -> u32 {
    var lo = 0u;
    var hi = params.counts.y;
    loop {
        if lo >= hi { break; }
        let middle = lo + (hi - lo) / 2u;
        if bins[middle].first <= draw { lo = middle + 1u; } else { hi = middle; }
    }
    if lo == 0u || draw >= bins[lo - 1u].end { return 0xffffffffu; }
    return lo - 1u;
}
fn outside(plane: vec4<f32>, bound: Bounds) -> bool {
    let center = dot(plane.xyz, bound.center.xyz);
    let radius = dot(abs(plane.xyz), bound.extent.xyz);
    // 保留既有独立视锥合同；不是本LOD的误差证书或M0遮挡保证。
    let epsilon = 0.00001 * (abs(center) + radius + abs(plane.w) + 1.0);
    return center + plane.w + radius < -epsilon;
}
fn in_frustum(bound: Bounds) -> bool {
    if !visibility_bound_valid(bound) { return true; }
    let r = transpose(params.view_projection);
    // TAA剔除涵盖完整±0.5px包络；LOD Select的像素误差与滞回不抖动。
    var rx = r[3];
    var ry = r[3];
    if params.levels[1].w == 1u {
        rx *= 1.0 + 0.5 / params.viewport.x;
        ry *= 1.0 + 0.5 / params.viewport.y;
    }
    return !outside(rx + r[0], bound) && !outside(rx - r[0], bound)
        && !outside(ry + r[1], bound) && !outside(ry - r[1], bound)
        && !outside(r[2], bound) && !outside(r[3] - r[2], bound);
}
fn visibility_flag(candidate: u32, bin_index: u32) -> u32 {
    if bin_index == 0xffffffffu { return 0u; }
    let bin = bins[bin_index];
    let draw = bin.route.z + candidate - bin.first;
    if draw >= params.source_counts.x || draw >= arrayLength(&references) { return 0u; }
    let choice = selected[params.counts.z * params.source_counts.x + draw];
    if (choice & 0x80000000u) != 0u { return 0u; }
    if (bin.route.w & 0x80000000u) == 0u && choice != bin.route.w { return 0u; }
    let reference = references[draw];
    if reference.x >= arrayLength(&metadata) || reference.x >= arrayLength(&bounds) { return 0u; }
    let object_info = metadata[reference.x];
    if !object_meta_valid(object_info, reference) || !main_visible(object_info.layer_data.x, object_info.layer_data.z, params.source_counts.z) { return 0u; }
    if !hlod_main_visible(object_info.layer_data.w) { return 0u; }
    let bound = bounds[reference.x];
    return select(0u, 1u, in_frustum(bound) && (view_distance_visible(bound) && occlusion_visible(bound)));
}
// 每八个相邻候选合并当前世界盒，父盒完全在视锥外时跳过整组的层、材质身份与遮挡访问。
// 各线程都到达屏障。空尾、异常盒和超出安全加减范围的组继续逐对象检查。
// 组内借用扫描暂存区，在恢复前保证所有读取者到达屏障。
fn cluster_intersects(candidate: u32, bin_index: u32, local: u32) -> bool {
    var leaf = 0xffffffffu;
    if bin_index != 0xffffffffu {
        let bin = bins[bin_index];
        let draw = bin.route.z + candidate - bin.first;
        if draw < params.source_counts.x && draw < arrayLength(&references) {
            let object = references[draw].x;
            if object < arrayLength(&bounds) { leaf = object; }
        }
    }
    sums[local] = leaf;
    workgroupBarrier();
    if local < 8u {
        var valid = true;
        var lo = vec3f(1e15);
        var hi = vec3f(-1e15);
        for (var i = 0u; i < 8u; i++) {
            let object = sums[8u*local+i];
            if object >= arrayLength(&bounds) { valid = false; break; }
            let b = bounds[object];
            let scale = abs(b.center.xyz) + b.extent.xyz;
            valid = valid && visibility_bound_valid(b) && all(scale < vec3f(1e15));
            let pad = (scale + vec3f(1.0)) * 0.00001;
            lo = min(lo, b.center.xyz - b.extent.xyz - pad);
            hi = max(hi, b.center.xyz + b.extent.xyz + pad);
        }
        let parent = Bounds(vec4f((lo + hi)*0.5, 1.0), vec4f((hi - lo)*0.5, 0.0));
        sums[local * 8u] = select(0u, 1u, !valid || in_frustum(parent));
    }
    workgroupBarrier();
    let keep = sums[local & 0xfffffff8u] != 0u;
    workgroupBarrier();
    return keep;
}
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
fn cull_scan(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(local_invocation_index) local: u32) {
    let candidate = linear_id(id, groups);
    var bin_index = 0xffffffffu;
    if candidate < params.counts.x { bin_index = candidate_bin(candidate); }
    var keep = true;
    if (params.source_counts.w & 4u) != 0u {
        keep = cluster_intersects(candidate, bin_index, local);
    }
    var value = 0u;
    if keep { value = visibility_flag(candidate, bin_index); }
    let sum = inclusive_scan(value, local);
    if candidate < params.counts.x { prefix[candidate] = sum; }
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
@compute @workgroup_size(64)
fn scatter_visible(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let candidate = linear_id(id, groups);
    if candidate >= params.counts.x { return; }
    var previous = 0u;
    if candidate % 64u != 0u { previous = prefix[candidate - 1u]; }
    if prefix[candidate] == previous { return; }
    let bin_index = candidate_bin(candidate);
    if bin_index == 0xffffffffu { return; }
    let bin = bins[bin_index];
    let offset = global_count(candidate + 1u) - global_count(bin.first) - 1u;
    visible[params.counts.w + bin.first + offset] = bin.route.z + candidate - bin.first;
}
@compute @workgroup_size(64)
fn write_arguments(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let bin_index = linear_id(id, groups);
    if bin_index >= params.counts.y { return; }
    let bin = bins[bin_index];
    let count = global_count(bin.end) - global_count(bin.first);
    let slot = params.counts.z * params.counts.y * 2u + bin_index;
    // 地址是候选压缩段；visible内容仍为原source引用，不能把候选当ObjectRef。
    let first_instance = select(0u, params.counts.w + bin.first, GLOBAL_FIRST_INSTANCE);
    if (bin.route.w & 0x80000000u) != 0u {
        // 地形的同页LOD和接缝模板只占静态目录；每个实例/视图只有一个提交槽。
        let choice = selected[params.counts.z * params.source_counts.x + bin.route.z] & 0x7fffffffu;
        let address = bins[params.counts.y + (bin.route.w & 0x7fffffffu) + choice];
        let base = bitcast<i32>(address.route.x);
        args[slot] = Args(address.end, select(0u, count, address.end != 0u), address.first, base, first_instance);
        args[slot + params.counts.y] = Args(address.index_count, select(0u, count, address.index_count != 0u), address.first_index, base, first_instance);
        return;
    }
    args[slot] = Args(bin.index_count, count, bin.first_index, 0, first_instance);
    args[slot + params.counts.y] = Args(bin.route.y, count, bin.route.x, 0, first_instance);
}
