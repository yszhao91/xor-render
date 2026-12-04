// 原始HDR Cube的level0背景；反射预滤波链不能代替作者天空。
struct SkyEnvironmentParameters {
    world_to_environment_0: vec4<f32>,
    world_to_environment_1: vec4<f32>,
    world_to_environment_2: vec4<f32>,
    intensity_mips_mode: vec4<f32>,
}
@group(1) @binding(0) var sky_source: texture_cube<f32>;
@group(1) @binding(1) var sky_sampler: sampler;
@group(1) @binding(2) var<uniform> sky_environment: SkyEnvironmentParameters;

@fragment
fn fs_hdr_sky(input: SkyOutput) -> @location(0) vec4<f32> {
    if (scene.depth_grid.w & 7u) != 0u { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let mode = sky_environment.intensity_mips_mode.z;
    // 显式大气负责背景，HDR源可独立供IBL；禁用环境仍按视图clear。
    if mode < 0.5 || (mode >= 1.5 && scene.sky_moon.w>0.0) {return preview_sky(input);}
    if mode < 1.5 {
        return vec4<f32>(encode_hdr(scene.canvas_clear_color.rgb), scene.canvas_clear_color.a);
    }
    let direction = sky_world_direction(input);
    let environment_direction = vec3<f32>(
        dot(sky_environment.world_to_environment_0.xyz, direction),
        dot(sky_environment.world_to_environment_1.xyz, direction),
        dot(sky_environment.world_to_environment_2.xyz, direction));
    let radiance = textureSampleLevel(sky_source, sky_sampler, environment_direction, 0.0).rgb;
    return vec4<f32>(encode_hdr(radiance * sky_environment.intensity_mips_mode.x), 1.0);
}
