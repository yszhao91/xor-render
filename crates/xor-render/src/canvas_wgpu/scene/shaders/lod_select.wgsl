// 真实source/view历史；进入0.8T、保留原T，任何身份或投影未知立即base。
struct LodObjectTransform { model: mat4x4<f32>, normal: array<vec4<f32>, 3> }
struct LodSource { local_min: vec4<f32>, local_max: vec4<f32>, levels: vec4<u32> }
struct LodHistory { owner: vec4<u32>, view: vec4<u32> }
struct LodParams {
    view_projection: mat4x4<f32>, counts: vec4<u32>, levels: array<vec4<u32>, 6>,
    source_counts: vec4<u32>, viewport: vec4<f32>, history: vec4<u32>
}
@group(0) @binding(0) var<storage, read> models: array<LodObjectTransform>;
@group(0) @binding(1) var<storage, read> references: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> metadata: array<ObjectMeta>;
@group(0) @binding(3) var<storage, read> sources: array<LodSource>;
@group(0) @binding(4) var<storage, read> errors: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> selected: array<u32>;
@group(0) @binding(6) var<storage, read_write> histories: array<LodHistory>;
@group(0) @binding(7) var<uniform> params: LodParams;

@compute @workgroup_size(64)
fn select_lod(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let draw = id.x + id.y * groups.x * 64u;
    if draw >= params.source_counts.x { return; }
    let destination = params.counts.z * params.source_counts.x + draw;
    if destination >= arrayLength(&selected) { return; }
    selected[destination] = 0u;
    // 空/重复view ID实际base，且不能借默认slot0清掉别的合法view历史。
    if params.history.w != 1u || params.history.x >= 16u
        || all(params.history.yz == vec2<u32>(0u)) { return; }
    let history_index = params.history.x * params.source_counts.x + draw;
    if history_index >= arrayLength(&histories) { return; }
    let previous = histories[history_index];
    histories[history_index] = LodHistory(vec4<u32>(0u), vec4<u32>(0u));
    if draw >= arrayLength(&references) || draw >= arrayLength(&sources)
        || params.viewport.z <= 0.0 || params.viewport.w <= 0.0 { return; }
    let reference = references[draw];
    if reference.x >= arrayLength(&models) || reference.x >= arrayLength(&metadata) { return; }
    let object_info = metadata[reference.x];
    // 当前合法history已清；隐藏源不能留下可借的粗层，Count还会独立过滤base。
    if !object_meta_valid(object_info, reference)
        || (object_info.identity.w != 0u && (params.source_counts.w & 1u) == 0u)
        || !main_visible(object_info.layer_data.x, object_info.layer_data.z, params.source_counts.z) { return; }
    let source = sources[draw];
    if source.levels.w == 1u || source.levels.z != 1u || source.levels.y <= 1u { return; }
    let metric = lod_metric(models[reference.x].model, params.view_projection, source.local_min.xyz, source.local_max.xyz);
    if metric.valid == 0u { return; }
    // 两个门槛使用完全相同的当前保守投影；不存在滞回扩大的质量上界。
    var safe = 0u;
    var enter = 0u;
    let projection = lod_projection(metric, params.viewport);
    for (var level = 1u; level < source.levels.y; level += 1u) {
        let index = source.levels.x + level;
        if index >= params.source_counts.y || index >= arrayLength(&errors) { break; }
        let factor=select(bitcast<f32>(source.levels.w),1.0,source.levels.w==0u);
        let gates = lod_error_gates(projection, errors[index].x*factor);
        if !gates.x { break; }
        safe = level;
        if gates.y { enter = level; }
    }
    let matched = all(previous.owner.xyz == reference.xyz)
        && all(previous.view.xy == params.history.yz)
        && previous.view.z == 1u && previous.view.w == 0u;
    var chosen = enter;
    if matched && previous.owner.w < source.levels.y && previous.owner.w <= safe {
        chosen = max(previous.owner.w, enter);
    }
    selected[destination] = chosen;
    histories[history_index] = LodHistory(
        vec4<u32>(reference.xyz, chosen), vec4<u32>(params.history.yz, 1u, 0u));
}
