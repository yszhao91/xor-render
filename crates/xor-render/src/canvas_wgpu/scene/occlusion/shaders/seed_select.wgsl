// 七Storage的真实GPU筛选；CPU只提供有界mesh目录，不计算可见结果。
struct Bin {
    source_first: u32, source_count: u32, first_index: u32, index_count: u32,
    output_first: u32, mirrored: u32, double_sided: u32, reserved: u32,
}
struct Args {
    index_count: u32, instance_count: atomic<u32>, first_index: u32,
    base_vertex: i32, first_instance: u32,
}
@group(0) @binding(0) var<storage, read> candidates: array<vec2<u32>>;
@group(0) @binding(1) var<storage, read> bins: array<Bin>;
@group(0) @binding(2) var<storage, read> references: array<vec4<u32>>;
@group(0) @binding(3) var<storage, read> metadata: array<ObjectMeta>;
@group(0) @binding(4) var<storage, read> materials: array<MaterialParams>;
@group(0) @binding(5) var<storage, read_write> selected: array<u32>;
@group(0) @binding(6) var<storage, read_write> arguments: array<Args>;
@group(0) @binding(7) var<uniform> counts: vec4<u32>;

@compute @workgroup_size(64)
fn initialize(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= counts.y { return; }
    let bin = bins[id.x];
    arguments[id.x].index_count = bin.index_count;
    atomicStore(&arguments[id.x].instance_count, 0u);
    arguments[id.x].first_index = bin.first_index;
    arguments[id.x].base_vertex = 0;
    arguments[id.x].first_instance = 0u;
}

@compute @workgroup_size(64)
fn select_seeds(@builtin(global_invocation_id) id: vec3<u32>,
                @builtin(num_workgroups) groups: vec3<u32>) {
    let index = id.x + id.y * groups.x * 64u;
    if index >= counts.x { return; }
    let candidate = candidates[index];
    if candidate.y >= counts.y || candidate.x >= arrayLength(&references) { return; }
    let reference = references[candidate.x];
    if reference.x >= arrayLength(&metadata) || reference.w >= arrayLength(&materials) { return; }
    let object_info = metadata[reference.x];
    // 合法交互对象仍进入公共保守superset；各view实际Depth按政策排除编辑保护对象。
    // 未知交互位/过时代次/作用域仍由统一资格先拒绝，不能洗为合法零位。
    if !object_meta_valid(object_info, reference) || (object_info.layer_data.z & 1u) != 0u
        || materials[reference.w].flags.w != -1.0 { return; }
    let bin = bins[candidate.y];
    let ordinal = atomicAdd(&arguments[candidate.y].instance_count, 1u);
    // 有界目录保证每bin恰有source_count个唯一候选，不依赖CPU读取atomic计数。
    selected[bin.output_first + ordinal] = candidate.x;
}

// 不创建额外Buffer：reserved保存首canonical bin，各物理片段共享它的真实选择数。
// select已完成后才分派本阶段，不能在同一分派里读其他workgroup未完成的atomic。
@compute @workgroup_size(64)
fn finalize_counts(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= counts.y { return; }
    let owner = bins[id.x].reserved;
    if owner >= counts.y || owner == id.x { return; }
    atomicStore(&arguments[id.x].instance_count,
                atomicLoad(&arguments[owner].instance_count));
}
