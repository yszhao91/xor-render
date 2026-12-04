// 读上一单mip Cube、写下一单mip D2Array，四子texel精确固体角。
@group(0) @binding(0) var source_cube: texture_cube<f32>;
@group(0) @binding(1) var cube_sampler: sampler;
@group(0) @binding(2) var destination: texture_storage_2d_array<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    let source_size = vec2<f32>(params.extent_face_mip.xy * 2u);
    // 精确相同的实际采样值直接保常量；非恒定HDR仍沿原正权积分，避免中心化消减。
    var anchor = vec3<f32>(0.0);
    var initialized = false;
    var constant = true;
    var sum = vec3<f32>(0.0);
    var area_sum = 0.0;
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let child = pixel * 2u + vec2<u32>(x, y);
            let lo = vec2<f32>(child) / source_size;
            let hi = vec2<f32>(child + vec2<u32>(1u)) / source_size;
            let direction = cube_direction(params.extent_face_mip.z, (lo + hi) * 0.5);
            let area = rectangle_area(2.0 * lo - vec2<f32>(1.0), 2.0 * hi - vec2<f32>(1.0));
            let sample = textureSampleLevel(source_cube, cube_sampler, direction, 0.0).rgb;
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
