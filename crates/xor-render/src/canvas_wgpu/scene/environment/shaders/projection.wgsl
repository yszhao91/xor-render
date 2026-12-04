// 实际source32单mip texel投影；面积和预权重写RGBA32F，不重复过滤或half舍入。
@group(0) @binding(0) var source_grid: texture_2d_array<f32>;
@group(0) @binding(1) var projection_directions: texture_storage_2d_array<rgba32float, write>;
@group(0) @binding(2) var projection_radiance: texture_storage_2d_array<rgba32float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    let size = vec2<f32>(params.extent_face_mip.xy);
    let lo = vec2<f32>(pixel) / size;
    let hi = vec2<f32>(pixel + vec2<u32>(1u)) / size;
    let direction = cube_direction(params.extent_face_mip.z, (lo + hi) * 0.5);
    let area = rectangle_area(2.0 * lo - vec2<f32>(1.0), 2.0 * hi - vec2<f32>(1.0));
    let position = vec2<i32>(pixel);
    let face = i32(params.extent_face_mip.z);
    // source view已固定实际mip，shader中的level0是该view的第一层。
    let radiance = textureLoad(source_grid, position, face, 0).rgb;
    textureStore(projection_radiance, position, face, vec4<f32>(radiance * area, area));
    textureStore(projection_directions, position, face, vec4<f32>(direction, 0.0));
}
