// 共享LocalLight64定义；目录只按空间覆盖筛选，光照层在真实FS累加前求交。
struct ClusterParams {
    view_projection: mat4x4<f32>,
    grid: vec4<u32>,
    dispatch: vec4<u32>,
    depth_eye: vec4<f32>,
    depth_forward: vec4<f32>,
    depth_slice: vec4<f32>,
    depth_grid: vec4<u32>,
}

// 全局Z位集只缩小实际灯行访问，未建立联合三维tile目录。
fn light_depth_slices(light: LocalLight) -> vec2<u32> {
    let full = vec2<u32>(0u, cluster.depth_grid.x - 1u);
    let center = local_view_depth(light.position_range.xyz, cluster.depth_eye.xyz, cluster.depth_forward.xyz);
    let radius = light.position_range.w * length(cluster.depth_forward.xyz);
    // 显式输入域下，为pos-eye、点积、半径和FS深度计算扩张误差；大坐标退化为保守多选。
    let magnitude = dot(abs(cluster.depth_forward.xyz), abs(light.position_range.xyz) + abs(cluster.depth_eye.xyz));
    let epsilon = (magnitude + abs(center) + radius + 1.0) * 0.000002;
    let minimum = center - radius - epsilon;
    let maximum = center + radius + epsilon;
    // 极窄域的映射系数相消会放大片元切片误差，整个Z范围回退，不能只扩一格当证明。
    if abs(cluster.depth_slice.z) > 65536.0 || abs(cluster.depth_slice.w) > 65536.0 {
        return full;
    }
    if maximum < cluster.depth_slice.x || minimum > cluster.depth_slice.y {
        return vec2<u32>(1u, 0u);
    }
    if minimum <= cluster.depth_slice.x && maximum >= cluster.depth_slice.y {
        return full;
    }
    let first = local_depth_index(minimum, cluster.depth_slice, cluster.depth_grid);
    let last = local_depth_index(maximum, cluster.depth_slice, cluster.depth_grid);
    // 保留端点相邻层，覆盖log/乘加舍入在切片边界两侧的差异。
    return vec2<u32>(select(0u, first - 1u, first > 0u), min(last + 1u, cluster.depth_grid.x - 1u));
}
@group(0) @binding(0) var<storage, read> local_lights: array<LocalLight>;
@group(0) @binding(1) var<storage, read_write> tile_masks: array<atomic<u32>>;
@group(0) @binding(2) var<uniform> cluster: ClusterParams;

// 球体的世界 AABB 保守包围点灯以及有限 range 聚光锥。
// AABB 全部位于正 w 半空间时，线性分式投影极值发生于其顶点。
// 若穿过眼平面或算术不有限，候选回退整个视图，绝不截断造成漏灯。
fn projected_tiles(light: LocalLight) -> vec4<u32> {
    var minimum = vec3<f32>(1e30);
    var maximum = vec3<f32>(-1e30);
    var minimum_w = 1e30;
    var maximum_w = -1e30;
    var conservative = false;
    for (var corner = 0u; corner < 8u; corner += 1u) {
        let sign = vec3<f32>(
            select(-1.0, 1.0, (corner & 1u) != 0u),
            select(-1.0, 1.0, (corner & 2u) != 0u),
            select(-1.0, 1.0, (corner & 4u) != 0u));
        let point = light.position_range.xyz + sign * light.position_range.w;
        let clip = cluster.view_projection * vec4<f32>(point, 1.0);
        if any(clip != clip) || any(abs(clip) > vec4<f32>(3e38)) {
            conservative = true;
            continue;
        }
        minimum_w = min(minimum_w, clip.w);
        maximum_w = max(maximum_w, clip.w);
        if clip.w > 0.000001 {
            let ndc = clip.xyz / clip.w;
            minimum = min(minimum, ndc);
            maximum = max(maximum, ndc);
        }
    }
    if !conservative && maximum_w <= 0.0 {
        return vec4<u32>(1u, 1u, 0u, 0u);
    }
    if conservative || minimum_w <= 0.000001 {
        return vec4<u32>(0u, 0u, cluster.grid.x - 1u, cluster.grid.y - 1u);
    }
    // 先检查真正视锥外，再扩一点浮点容差覆盖恰贴 tile/视锥边界。
    let epsilon = 0.00001;
    if maximum.x < -1.0 - epsilon || minimum.x > 1.0 + epsilon
        || maximum.y < -1.0 - epsilon || minimum.y > 1.0 + epsilon
        || maximum.z < -epsilon || minimum.z > 1.0 + epsilon {
        return vec4<u32>(1u, 1u, 0u, 0u);
    }
    let uv_min = clamp(vec2<f32>(minimum.x, -maximum.y) * 0.5 + 0.5 - epsilon, vec2<f32>(0.0), vec2<f32>(1.0));
    let uv_max = clamp(vec2<f32>(maximum.x, -minimum.y) * 0.5 + 0.5 + epsilon, vec2<f32>(0.0), vec2<f32>(1.0));
    let dimensions = vec2<f32>(cluster.dispatch.yz);
    let lower = min(vec2<u32>(uv_min * dimensions / 32.0), cluster.grid.xy - vec2<u32>(1u));
    let upper = min(vec2<u32>(uv_max * dimensions / 32.0), cluster.grid.xy - vec2<u32>(1u));
    return vec4<u32>(lower, upper);
}

@compute @workgroup_size(64)
fn build_light_tiles(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let index = (group.x + group.y * cluster.dispatch.x) * 64u + lane;
    if index >= cluster.grid.w {
        return;
    }
    let bounds = projected_tiles(local_lights[index]);
    let word = index / 32u;
    let bit = 1u << (index % 32u);
    for (var y = bounds.y; y <= bounds.w; y += 1u) {
        for (var x = bounds.x; x <= bounds.z; x += 1u) {
            let address = (y * cluster.grid.x + x) * cluster.grid.z + word;
            atomicOr(&tile_masks[address], bit);
        }
    }
    if cluster.depth_grid.z != 0u {
        let depth = light_depth_slices(local_lights[index]);
        for (var slice = depth.x; slice <= depth.y; slice += 1u) {
            let address = cluster.depth_grid.y + slice * cluster.grid.z + word;
            atomicOr(&tile_masks[address], bit);
        }
    }
}
