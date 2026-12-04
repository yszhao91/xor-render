// roughness轴q²与FS sqrt(r)*8一致，目标mip0也执行16子区求积。
@group(0) @binding(0) var source_cube: texture_cube<f32>;
@group(0) @binding(1) var cube_sampler: sampler;
@group(0) @binding(2) var destination: texture_storage_2d_array<rgba16float, write>;

fn area_prefilter(pixel: vec2<u32>) -> vec3<f32> {
    let size = vec2<f32>(params.extent_face_mip.xy);
    var sum = vec3<f32>(0.0);
    var area_sum = 0.0;
    for (var y = 0u; y < 4u; y++) {
        for (var x = 0u; x < 4u; x++) {
            let cell = vec2<f32>(f32(x), f32(y));
            let lo = (vec2<f32>(pixel) + cell * 0.25) / size;
            let hi = (vec2<f32>(pixel) + (cell + vec2<f32>(1.0)) * 0.25) / size;
            let direction = cube_direction(params.extent_face_mip.z, (lo + hi) * 0.5);
            let area = rectangle_area(2.0 * lo - vec2<f32>(1.0), 2.0 * hi - vec2<f32>(1.0));
            sum += textureSampleLevel(source_cube, cube_sampler, direction, source_lod(area, direction)).rgb * area;
            area_sum += area;
        }
    }
    return sum / area_sum;
}
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    var result = vec3<f32>(0.0);
    if params.counts_origin.w == 0u {
        result = area_prefilter(pixel);
    } else {
        let normal = cube_direction(params.extent_face_mip.z,
            (vec2<f32>(pixel) + vec2<f32>(0.5)) / vec2<f32>(params.extent_face_mip.xy));
        let basis = tangent_basis(normal);
        let roughness = params.roughness_misc.x;
        let count = params.counts_origin.x;
        var sum = vec3<f32>(0.0);
        var weight = 0.0;
        for (var i = 0u; i < count; i++) {
            let half_vector = normalize(basis * importance_ggx(hammersley(i, count), roughness));
            let no_h = dot(normal, half_vector);
            let vo_h = no_h;
            let direction = normalize(2.0 * vo_h * half_vector - normal);
            let no_l = dot(normal, direction);
            if no_l > 0.0 && no_h > 0.0 && vo_h > 0.0 {
                let pdf = distribution_ggx(normal, half_vector, roughness) * no_h / (4.0 * vo_h);
                if pdf > 0.0 {
                    let lod = source_lod(1.0 / (f32(count) * pdf), direction);
                    sum += textureSampleLevel(source_cube, cube_sampler, direction, lod).rgb * no_l;
                    weight += no_l;
                }
            }
        }
        // Hammersley首H=N使合法域必有正权重；这里仍定义异常零权重回退。
        if weight > 0.0 { result = sum / weight; }
        else { result = textureSampleLevel(source_cube, cube_sampler, normal, 0.0).rgb; }
    }
    textureStore(destination, vec2<i32>(pixel), i32(params.extent_face_mip.z), vec4<f32>(result, 1.0));
}
