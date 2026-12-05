// 两条入口共用的逻辑记录；属性ABI7/Storage ABI9，normal_0.w手性、normal_1.w交互标志。
struct SceneInstanceData {
    model_0: vec4<f32>,
    model_1: vec4<f32>,
    model_2: vec4<f32>,
    model_3: vec4<f32>,
    normal_0: vec4<f32>,
    normal_1: vec4<f32>,
    normal_2: vec4<f32>,
    tint: vec4<f32>,
    valid: u32,
    material_slot: u32,
    layers: u32,
    lighting_layers: u32,
    shadow_flags: u32,
}

fn model_matrix(instance: SceneInstanceData) -> mat4x4<f32> {
    return mat4x4<f32>(instance.model_0, instance.model_1, instance.model_2, instance.model_3);
}
