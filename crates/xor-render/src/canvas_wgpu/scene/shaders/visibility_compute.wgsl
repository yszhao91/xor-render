// 世界 AABB 保守剔除及有序分层压缩。GPU Gems 3 的块扫描适配到 WGSL 阶段依赖。
struct Bounds { center: vec4<f32>, extent: vec4<f32> }
struct Bin { first: u32, end: u32, first_index: u32, index_count: u32, reserved: vec4<u32> }
// 与 indexed-indirect 的20B ABI一致；默认保留逐draw动态base的旧合同。
override GLOBAL_FIRST_INSTANCE: bool = false;
// 独立caster PSO显式开启；主图及空间目录保持原政策与独立输出。
override SHADOW_CASTERS: bool = false;
struct Args { index_count: u32, count: u32, first_index: u32, base_vertex: i32, first_instance: u32 }
struct Params { view_projection: mat4x4<f32>, counts: vec4<u32>, levels: array<vec4<u32>, 6> }
@group(0) @binding(0) var<storage, read> bounds: array<Bounds>;
@group(0) @binding(1) var<storage, read> references: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> metadata: array<ObjectMeta>;
@group(0) @binding(3) var<storage, read> bins: array<Bin>;
@group(0) @binding(4) var<storage, read_write> visible: array<u32>;
@group(0) @binding(5) var<storage, read_write> args: array<Args>;
@group(0) @binding(6) var<storage, read_write> prefix: array<u32>;
@group(0) @binding(7) var<uniform> params: Params;
@group(0) @binding(8) var<uniform> scan_stage: vec4<u32>;
var<workgroup> sums: array<u32, 64>;

// 二维分派覆盖大规模尾部，不能把工作组上限误当候选上限。
fn linear_id(id: vec3<u32>, groups: vec3<u32>) -> u32 { return id.x + id.y * groups.x * 64u; }
fn outside(plane: vec4<f32>, bound: Bounds) -> bool {
    let center = dot(plane.xyz, bound.center.xyz);
    let radius = dot(abs(plane.xyz), bound.extent.xyz);
    let epsilon = 0.00001 * (abs(center) + radius + abs(plane.w) + 1.0);
    return center + plane.w + radius < -epsilon;
}
// 每层只有一段实例索引。保留与任一重画窗口相交的实例，最终仍由原 scissor 裁剪。
fn shadow_window(r: mat4x4<f32>, bound: Bounds, lo: u32, hi: u32) -> bool {
    let a = unpack2x16unorm(lo) * 2.0 - 1.0;
    let b = unpack2x16unorm(hi) * 2.0 - 1.0;
    return !outside(r[0] - r[3] * a.x, bound) && !outside(r[3] * b.x - r[0], bound)
        && !outside(r[1] - r[3] * a.y, bound) && !outside(r[3] * b.y - r[1], bound);
}
fn in_frustum(bound: Bounds) -> bool {
    if !visibility_bound_valid(bound) { return true; }
    let r = transpose(params.view_projection);
    if SHADOW_CASTERS {
        let band = bitcast<vec4<f32>>(vec4<u32>(params.levels[0].z, params.levels[1].z,
            params.levels[2].z, params.levels[3].z));
        if band.z < band.w {
            // 投影只依赖灯光 XY。相机外的遮挡物沿同一条光线仍在范围内。
            let axis = band.x * r[0] + band.y * r[1];
            if outside(axis - band.z * r[3], bound) || outside(band.w * r[3] - axis, bound) { return false; }
        }
    }
    if SHADOW_CASTERS && params.levels[3].w != 0u {
        return !outside(r[2], bound) && !outside(r[3] - r[2], bound)
            && (shadow_window(r, bound, params.levels[2].w, params.levels[3].w)
                || (params.levels[5].w != 0u && shadow_window(r, bound, params.levels[4].w, params.levels[5].w)));
    }
    // z∈[0,w]；近平面不可使用 OpenGL 的 z+w。接触边界始终保留。
    return !outside(r[3] + r[0], bound) && !outside(r[3] - r[0], bound)
        && !outside(r[3] + r[1], bound) && !outside(r[3] - r[1], bound)
        && !outside(r[2], bound) && !outside(r[3] - r[2], bound);
}
fn visibility_flag(draw: u32) -> u32 {
    if draw >= params.counts.x || draw >= arrayLength(&references) { return 0u; }
    let reference = references[draw];
    if reference.x >= arrayLength(&metadata) || reference.x >= arrayLength(&bounds) { return 0u; }
    let object_info = metadata[reference.x];
    if !object_meta_valid(object_info, reference) { return 0u; }
    if SHADOW_CASTERS {
        if hlod_proxy(object_info.layer_data.w) { return 0u; }
        // canonical owner的相邻页alias具有相同source范围与投影资格。
        var lo = 0u;
        var hi = params.counts.y;
        loop {
            if lo >= hi { break; }
            let middle = lo + (hi - lo) / 2u;
            if bins[middle].first <= draw { lo = middle + 1u; } else { hi = middle; }
        }
        if lo == 0u { return 0u; }
        let bin = bins[lo - 1u];
        if draw >= bin.end || bin.reserved.z != 1u
            || !shadow_visible(object_info.layer_data.x, object_info.layer_data.y,
                object_info.layer_data.z, params.levels[0].w, params.levels[1].w) { return 0u; }
    } else if !main_visible(object_info.layer_data.x, object_info.layer_data.z, params.levels[0].w) {
        return 0u;
    }
    if !SHADOW_CASTERS && !hlod_main_visible(object_info.layer_data.w) { return 0u; }
    let bound = bounds[reference.x];
    // 相机距离不能借主图政策删去独立光源的投影来源。
    return select(0u, 1u, in_frustum(bound) && (SHADOW_CASTERS || (view_distance_visible(bound) && occlusion_visible(bound))));
}

// Blelloch 上扫/下扫，共享内存加法为 O(64)；所有尾部线程也必须参与屏障。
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
    let draw = linear_id(id, groups);
    let sum = inclusive_scan(visibility_flag(draw), local);
    if draw < params.counts.x { prefix[draw] = sum; }
    // 只有一个工作组时，所有 lane（包括尾部）在同一个屏障相遇。
    // 有序散射和间接命令只读同一份前缀，写各自的输出，无需设备级二次同步。
    // FXC 不能证明运行期计数一致。屏障只受编译期常量控制，所有线程均先同步。
    if FUSE_SMALL {
        // 最后一次扫描屏障后每线程只读自己的槽。复用原共享数组发布包含式前缀，
        // 单组散射和两类参数都不再从全局内存回读。跨组仍写上面的 prefix。
        if LOCAL_PREFIX {
            sums[local] = sum;
            workgroupBarrier();
        } else {
            storageBarrier();
        }
        if params.counts.x <= 64u && params.counts.y <= 64u {
            scatter_draw(draw);
            emit_bin(draw);
        }
    }
}

// 每块尾部已有完整块和；更高层只扫描这些块和，不让单线程串行遍历全部候选。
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

// 查询 [0,end) 全局计数，逐层补足此前完整块，成本不随 N 线性增长。
fn global_count(end: u32) -> u32 {
    if end == 0u { return 0u; }
    var index = end - 1u;
    // 只有融合 cull_scan 启用该编译常量，调用点已验证单组范围。
    if FUSE_SMALL && LOCAL_PREFIX { return sums[index]; }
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
fn write_arguments(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let batch = group.x + group.y * groups.x;
    let first = (params.counts.y + 63u) / 64u;
    if batch < first {
        emit_bin(linear_id(id, groups));
    } else if !SHADOW_CASTERS && GLOBAL_FIRST_INSTANCE && params.levels[1].w != 0u {
        order_instances(params.levels[1].w - 1u + batch - first, lane);
    }
}

fn emit_bin(draw: u32) {
    if draw < params.counts.y {
        let bin = bins[draw];
        let dst = params.counts.z * params.counts.y * 2u + draw;
        let count = global_count(bin.end) - global_count(bin.first);
        // global模式直接寻址这个view/bin的真实visible段，不能使用全局前缀计数。
        let first_instance = select(0u, params.counts.w + bin.first, GLOBAL_FIRST_INSTANCE);
        args[dst] = Args(bin.index_count, count, bin.first_index, 0, first_instance);
        // 表面和可交换边线共享稳定引用段；各自的 index 范围与间接参数独立。
        args[dst + params.counts.y] = Args(bin.reserved.y, count, bin.reserved.x, 0, first_instance);
        // 仅普通可见性版本拥有追加的深度命令。原始颜色、阴影与线框的地址都保持不动。
        if !SHADOW_CASTERS && GLOBAL_FIRST_INSTANCE && bin.reserved.w != 0u {
            depth_arguments(bin.reserved.zw, count, first_instance);
        }
    }
}

// N 规模搬运不承载 B 规模参数分支；两个独立 pass 都只读已完成的扫描结果。
@compute @workgroup_size(64)
fn scatter_visible(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    scatter_draw(linear_id(id, groups));
}

fn scatter_draw(draw: u32) {
    if draw >= params.counts.x { return; }
    var previous = 0u;
    if FUSE_SMALL && LOCAL_PREFIX {
        if draw > 0u { previous = sums[draw - 1u]; }
        if sums[draw] == previous { return; }
    } else {
        if draw % 64u != 0u { previous = prefix[draw - 1u]; }
        if prefix[draw] == previous { return; }
    }
    var lo = 0u;
    var hi = params.counts.y;
    loop {
        if lo >= hi { break; }
        let middle = lo + (hi - lo) / 2u;
        if bins[middle].first <= draw { lo = middle + 1u; } else { hi = middle; }
    }
    if lo == 0u { return; }
    let bin = bins[lo - 1u];
    if draw >= bin.end { return; }
    let offset = global_count(draw + 1u) - global_count(bin.first) - 1u;
    // 保持批次内来源先后；不存在原子追加导致的重叠表面随机覆盖。
    visible[params.counts.w + bin.first + offset] = draw;
}

// 目录尾行以 8 个字存储世界包围盒和物理索引范围。每个视口有独立的 32 条深度命令。
// 与原始主图共享同一可见实例段。分簇只决定提前建立深度的部分，不裁掉正式着色命令。
fn cluster_center(row: Bin) -> vec3f {
    return bitcast<vec3f>(vec3u(row.first, row.end, row.first_index));
}
fn depth_arguments(address: vec2u, count: u32, first_instance: u32) {
    let start = cluster_center(bins[address.x]);
    let finish = cluster_center(bins[address.x + 31u]);
    // 透视按 clip.w 测距，正交使用反向 Z。
    let delta = params.view_projection * vec4f(finish - start, 0.0);
    let reverse = select((delta.w < 0.0), (delta.z > 0.0), delta.w == 0.0);
    for (var i=0u; i<32u; i++) {
        let row = bins[address.x + select(i, 31u-i, reverse)];
        let center = cluster_center(row);
        let extent = bitcast<vec3f>(row.reserved.xyz);
        let guard = 0.00001 * (1.0 + length(abs(center) + extent));
        let bound = Bounds(vec4f(center, 1.0), vec4f(extent, guard));
        let live = count > 0u && in_frustum(bound) && occlusion_visible(bound);
        args[address.y + params.counts.z*32u + i] =
            Args(row.reserved.w, select(0u, count, live), row.index_count, 0, first_instance);
    }
}
