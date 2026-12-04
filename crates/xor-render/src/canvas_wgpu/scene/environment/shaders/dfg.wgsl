// 当前相关Smith单散射DFG；失败样本贡献0，始终除完整512个样本。
@group(0) @binding(2) var destination: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    let uv = (vec2<f32>(pixel) + vec2<f32>(0.5)) / vec2<f32>(params.extent_face_mip.xy);
    let no_v = uv.x;
    let roughness = 0.04 + 0.96 * uv.y;
    let view = vec3<f32>(sqrt(max(0.0, 1.0 - no_v * no_v)), 0.0, no_v);
    let count = params.counts_origin.x;
    var integrated = vec2<f32>(0.0);
    for (var i = 0u; i < count; i++) {
        let half_vector = importance_ggx(hammersley(i, count), roughness);
        let no_h = half_vector.z;
        let vo_h = dot(view, half_vector);
        let light = 2.0 * vo_h * half_vector - view;
        let no_l = light.z;
        if no_l > 0.0 && no_h > 0.0 && vo_h > 0.0 {
            let weight = 4.0 * vo_h * visibility_times_cosine(no_v, no_l, roughness) / no_h;
            let p = clamp(1.0 - vo_h, 0.0, 1.0);
            let fresnel = p * p * p * p * p;
            integrated += vec2<f32>((1.0 - fresnel) * weight, fresnel * weight);
        }
    }
    textureStore(destination, vec2<i32>(pixel), vec4<f32>(integrated / f32(count), 0.0, 1.0));
}
