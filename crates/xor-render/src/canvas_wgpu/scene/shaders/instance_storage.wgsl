// ABI v8（metadata.identity.w为bit0悬停/bit1选择/bit2内部工具）：16 B 绘制引用携带独立材质参数索引，对象变换与外观不重复。
struct ObjectTransform {
    model_0: vec4<f32>, model_1: vec4<f32>, model_2: vec4<f32>, model_3: vec4<f32>,
    normal_0: vec4<f32>, normal_1: vec4<f32>, normal_2: vec4<f32>,
}
@group(0) @binding(1) var<storage, read> object_transforms: array<ObjectTransform>;
@group(0) @binding(2) var<storage, read> object_appearances: array<vec4<f32>>;
// 引用：slot/generation/scope/material_slot；Meta32为identity与整数layer_data两vec4。
@group(0) @binding(3) var<storage, read> draw_object_refs: array<vec4<u32>>;
@group(0) @binding(4) var<storage, read> object_metadata: array<ObjectMeta>;

struct SceneInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tangent: vec4<f32>,
    @builtin(instance_index) instance_slot: u32,
}

// 必须在入口读取 builtin 再传入标量；Naga/DX12 才能补偿 first_instance。
// 直接把整个输入结构传给辅助函数会丢失该补偿（实际跨批次图像回归覆盖）。
fn load_instance(_input: SceneInput, instance_slot: u32) -> SceneInstanceData {
    return storage_instance(instance_slot, false);
}

// 已通过主图 GPU 筛选的索引可复用同版身份校验。所有物理长度检查仍在读取前完成。
fn storage_instance(instance_slot: u32, checked_by_visibility: bool) -> SceneInstanceData {
    var invalid: SceneInstanceData;
    if instance_slot >= arrayLength(&draw_object_refs) { return invalid; }
    let reference = draw_object_refs[instance_slot];
    if reference.x >= arrayLength(&object_metadata)
        || reference.x >= arrayLength(&object_transforms)
        || reference.x >= arrayLength(&object_appearances) { return invalid; }
    let object_info = object_metadata[reference.x];
    if !checked_by_visibility && !object_meta_valid(object_info, reference) { return invalid; }
    let identity = object_info.identity;
    let transform = object_transforms[reference.x];
    return SceneInstanceData(transform.model_0, transform.model_1, transform.model_2,
        transform.model_3, transform.normal_0, vec4<f32>(transform.normal_1.xyz, f32(identity.w)), transform.normal_2,
        object_appearances[reference.x], 1u, reference.w, object_info.layer_data.x,
        object_info.layer_data.y, object_info.layer_data.z);
}
