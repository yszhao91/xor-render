// 全景LOD0的16子区面积求积，不将HDR先压到RGBA8。
@group(0) @binding(0) var panorama: texture_2d<f32>;
@group(0) @binding(1) var panorama_sampler: sampler;
@group(0) @binding(2) var destination: texture_storage_2d_array<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    let size = vec2<f32>(params.extent_face_mip.xy);
    // 精确相同的实际采样值直接保常量；非恒定HDR仍沿原正权积分，避免中心化消减。
    var anchor = vec3<f32>(0.0);
    var initialized = false;
    var constant = true;
    var sum = vec3<f32>(0.0);
    var area_sum = 0.0;
    for (var y = 0u; y < 4u; y++) {
        for (var x = 0u; x < 4u; x++) {
            let cell = vec2<f32>(f32(x), f32(y));
            let lo_uv = (vec2<f32>(pixel) + cell * 0.25) / size;
            let hi_uv = (vec2<f32>(pixel) + (cell + vec2<f32>(1.0)) * 0.25) / size;
            let direction = cube_direction(params.extent_face_mip.z, (lo_uv + hi_uv) * 0.5);
            let uv = vec2<f32>(0.5 + atan2(direction.z, direction.x) / (2.0 * PI),
                0.5 - asin(clamp(direction.y, -1.0, 1.0)) / PI);
            let area = rectangle_area(2.0 * lo_uv - vec2<f32>(1.0),
                2.0 * hi_uv - vec2<f32>(1.0));
            let sample = textureSampleLevel(panorama, panorama_sampler, uv, 0.0).rgb;
            if !initialized { anchor = sample; initialized = true; }
            constant = constant && all(sample == anchor);
            sum += sample * area;
            area_sum += area;
        }
    }
    var result = sum / area_sum;
    if initialized && constant { result = anchor; }
    textureStore(destination, vec2<i32>(pixel), i32(params.extent_face_mip.z),
        vec4<f32>(result, 1.0));
}
