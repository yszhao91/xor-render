// V=N 的同一Charlie D/V带权环境卷积；全零权重是明确极窄峰数值退化。
@group(0) @binding(0) var sheen_source: texture_cube<f32>;
@group(0) @binding(1) var sheen_sampler: sampler;
@group(0) @binding(2) var sheen_destination: texture_storage_2d_array<rgba16float, write>;
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    let n = cube_direction(params.extent_face_mip.z,
        (vec2<f32>(pixel) + vec2<f32>(0.5)) / vec2<f32>(params.extent_face_mip.xy));
    let basis = tangent_basis(n);
    let count = params.counts_origin.x;
    let roughness = params.roughness_misc.x;
    // 常量源无需经权重商再写half；非恒定源保留原正权求和，不能消减高动态峰。
    let anchor = textureSampleLevel(sheen_source, sheen_sampler, n, 0.0).rgb;
    var constant = true;
    var radiance = vec3<f32>(0.0);
    var total_weight = 0.0;
    for (var i = 0u; i < count; i++) {
        let local_light = sheen_cosine_sample(hammersley(i, count));
        let weight = sheen_kernel_weight(vec3<f32>(0.0, 0.0, 1.0), local_light, roughness);
        if weight > 0.0 {
            let light = basis * local_light;
            let pdf = local_light.z / PI;
            let lod = source_lod(1.0 / (f32(count) * pdf), light);
            let sample = textureSampleLevel(sheen_source, sheen_sampler, light, lod).rgb;
            constant = constant && all(sample == anchor);
            radiance += sample * weight;
            total_weight += weight;
        }
    }
    var result = anchor;
    if total_weight > 0.0 && !constant { result = radiance / total_weight; }
    textureStore(sheen_destination, vec2<i32>(pixel), i32(params.extent_face_mip.z),
        vec4<f32>(result, 1.0));
}
