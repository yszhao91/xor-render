// 输出离散E/π；遍历全部source32单元，并校正常量场的有限求积尺度。
@group(0) @binding(0) var projection_radiance: texture_2d_array<f32>;
@group(0) @binding(1) var projection_directions: texture_2d_array<f32>;
@group(0) @binding(2) var destination: texture_storage_2d_array<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    let normal = cube_direction(params.extent_face_mip.z,
        (vec2<f32>(pixel) + vec2<f32>(0.5)) / vec2<f32>(params.extent_face_mip.xy));
    let count = params.counts_origin.x;
    let grid_size = textureDimensions(projection_radiance, 0);
    let face_texels = grid_size.x * grid_size.y;
    var sum = vec3<f32>(0.0);
    var weight_sum = 0.0;
    for (var i = 0u; i < count; i++) {
        let face = i32(i / face_texels);
        let cell_index = i % face_texels;
        let position = vec2<i32>(i32(cell_index % grid_size.x), i32(cell_index / grid_size.x));
        let direction = textureLoad(projection_directions, position, face, 0).rgb;
        let cosine = max(dot(normal, direction), 0.0);
        if cosine > 0.0 {
            let weighted = textureLoad(projection_radiance, position, face, 0);
            sum += weighted.rgb * cosine;
            weight_sum += weighted.a * cosine;
        }
    }
    // 六面对称的正面积单元覆盖球面，任意单位N都有正权重；不加偏置epsilon。
    // 只防止f32累计越过已经验证的合法源上界，独立原HDR oracle仍按连续E/π验收。
    let diffuse = clamp(sum / weight_sum, vec3<f32>(0.0), vec3<f32>(65504.0));
    textureStore(destination, vec2<i32>(pixel), i32(params.extent_face_mip.z),
        vec4<f32>(diffuse, 1.0));
}
