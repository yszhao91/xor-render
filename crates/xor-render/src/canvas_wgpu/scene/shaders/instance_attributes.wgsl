// 无顶点阶段 Storage 配额的兼容路径；直接实例属性与 Storage 使用相同 ABI。
struct SceneInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tangent: vec4<f32>,
    @location(5) model_0: vec4<f32>,
    @location(6) model_1: vec4<f32>,
    @location(7) model_2: vec4<f32>,
    @location(8) model_3: vec4<f32>,
    @location(9) normal_0: vec4<f32>,
    @location(10) normal_1: vec4<f32>,
    @location(11) normal_2: vec4<f32>,
    @location(12) tint: vec4<f32>,
    // 144B实例末尾全部整数；仍只有location13，不增加第十五个attribute。
    @location(13) layers: vec4<u32>,
    @builtin(instance_index) instance_slot: u32,
}

fn load_instance(input: SceneInput, _instance_slot: u32) -> SceneInstanceData {
    return SceneInstanceData(input.model_0, input.model_1, input.model_2, input.model_3,
        input.normal_0, input.normal_1, input.normal_2, input.tint,
        select(0u, 1u, shadow_flags_valid(input.layers.z) && input.layers.w == 0u),
        0u, input.layers.x, input.layers.y, input.layers.z);
}
