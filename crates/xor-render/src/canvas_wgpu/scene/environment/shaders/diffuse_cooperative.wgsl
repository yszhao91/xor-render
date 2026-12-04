// 全部source32单元不变；每输出64路正权重部分和，用1KiB工作组内存归约。
@group(0) @binding(0) var projection_radiance: texture_2d_array<f32>;
@group(0) @binding(1) var projection_directions: texture_2d_array<f32>;
@group(0) @binding(2) var destination: texture_storage_2d_array<rgba16float, write>;
var<workgroup> partials: array<vec4<f32>, 64>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(workgroup_id) group: vec3<u32>,
        @builtin(local_invocation_index) lane: u32) {
    let pixel = group.xy + params.counts_origin.yz;
    let normal = cube_direction(params.extent_face_mip.z,
        (vec2<f32>(pixel) + vec2<f32>(0.5)) / vec2<f32>(params.extent_face_mip.xy));
    let count = params.counts_origin.x;
    let grid_size = textureDimensions(projection_radiance, 0);
    let face_texels = grid_size.x * grid_size.y;
    var partial = vec4<f32>(0.0);
    // 6144=96×64；每lane恰好96单元，无遗漏或重复，不减少原积分样本。
    for (var batch = 0u; batch < count / 64u; batch++) {
        let i = batch * 64u + lane;
        let face = i32(i / face_texels);
        let cell_index = i % face_texels;
        let position = vec2<i32>(i32(cell_index % grid_size.x), i32(cell_index / grid_size.x));
        let direction = textureLoad(projection_directions, position, face, 0).rgb;
        let cosine = max(dot(normal, direction), 0.0);
        if cosine > 0.0 {
            let weighted = textureLoad(projection_radiance, position, face, 0);
            partial += weighted * cosine;
        }
    }
    partials[lane] = partial;
    workgroupBarrier();
    // 条件写与无条件barrier分开；六层加首同步共7次，任何lane不得早return。
    for (var stride = 32u; stride > 0u; stride = stride / 2u) {
        if lane < stride {
            partials[lane] = partials[lane] + partials[lane + stride];
        }
        workgroupBarrier();
    }
    if lane == 0u && pixel_valid(pixel) {
        // 常量守恒和合法源上界沿原Serial定义；不加epsilon，不补未知HDR截断。
        let sum = partials[0];
        let diffuse = clamp(sum.rgb / sum.a, vec3<f32>(0.0), vec3<f32>(65504.0));
        textureStore(destination, vec2<i32>(pixel), i32(params.extent_face_mip.z),
            vec4<f32>(diffuse, 1.0));
    }
}
