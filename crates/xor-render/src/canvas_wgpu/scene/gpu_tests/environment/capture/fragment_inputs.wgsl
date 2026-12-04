// 只观察真实生产VS/BG和Fragment输入；不调用CPU期望NoV，不替换生产照明输出。
struct FObservedInput {
    normal: vec3<f32>,
    view: vec3<f32>,
    roughness: f32,
    metallic: f32,
    occlusion: f32,
    base: vec3<f32>,
}
fn f_observed_input(input: SceneOutput, front: bool) -> FObservedInput {
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    let material = load_material(input);
    let sampled_pbr = textureSampleGrad(metallic_roughness_texture, material_sampler, input.uv,
        uv_dx * material_sampling.scale_23.xy, uv_dy * material_sampling.scale_23.xy);
    let sampled_occlusion = textureSampleGrad(occlusion_texture, material_sampler, input.uv,
        uv_dx * material_sampling.scale_23.zw, uv_dy * material_sampling.scale_23.zw).r;
    return FObservedInput(
        surface_normal(input, material, front, uv_dx, uv_dy), view_direction(input.world_position),
        clamp(material.pbr.y * sampled_pbr.g, 0.04, 1.0),
        clamp(material.pbr.x * sampled_pbr.b, 0.0, 1.0),
        mix(1.0, sampled_occlusion, material.pbr.z),
        input.color.rgb * material.base_color.rgb
            * textureSampleGrad(base_color_texture, material_sampler, input.uv,
                uv_dx * material_sampling.scale_01.xy, uv_dy * material_sampling.scale_01.xy).rgb,
    );
}
@fragment fn fs_f_view(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    let actual = f_observed_input(input, front);
    return vec4<f32>(actual.view, actual.roughness);
}
@fragment fn fs_f_normal(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    let actual = f_observed_input(input, front);
    return vec4<f32>(actual.normal, dot(actual.normal, actual.view));
}
@fragment fn fs_f_dfg(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    let actual = f_observed_input(input, front);
    let r = clamp(actual.roughness, 0.04, 1.0);
    let uv = vec2<f32>(clamp(dot(actual.normal, actual.view), 0.0, 1.0), (r - 0.04) / 0.96);
    let value = textureSampleLevel(environment_dfg, environment_sampler, uv, 0.0).xy;
    return vec4<f32>(value, uv);
}
@fragment fn fs_f_scalars(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    let actual = f_observed_input(input, front);
    return vec4<f32>(sqrt(clamp(actual.roughness, 0.04, 1.0)) * environment.intensity_max_lod_mode.y,
        actual.metallic, actual.occlusion, environment.intensity_max_lod_mode.x);
}

// 实际base含VS tint/材质/贴图；固定+Z不触发生产grid改色分支。
@fragment fn fs_f_base(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    return vec4<f32>(f_observed_input(input, front).base, 1.0);
}
@fragment fn fs_f_diffuse(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    let actual = f_observed_input(input, front);
    return textureSampleLevel(environment_diffuse, environment_sampler,
        environment_direction(actual.normal), 0.0);
}
@fragment fn fs_f_prefilter(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    let actual = f_observed_input(input, front);
    return textureSampleLevel(environment_prefilter, environment_sampler,
        environment_direction(reflect(-actual.view, actual.normal)),
        sqrt(clamp(actual.roughness, 0.04, 1.0)) * environment.intensity_max_lod_mode.y);
}
fn f_raw_indirect(actual: FObservedInput) -> vec3<f32> {
    // 直接调用原生产函数；不在观察仪表重写BRDF或间接项。
    return indirect_environment(actual.base, actual.normal, actual.view,
        actual.metallic, actual.roughness, actual.occlusion);
}
@fragment fn fs_f_indirect(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    return vec4<f32>(f_raw_indirect(f_observed_input(input, front)), 1.0);
}
@fragment fn fs_f_encoded(input: SceneOutput, @builtin(front_facing) front: bool)
    -> @location(0) vec4<f32> {
    return vec4<f32>(encode_hdr(f_raw_indirect(f_observed_input(input, front))), 1.0);
}
