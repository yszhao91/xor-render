// .r为实际有界缩放；.g保存原有限积分，不能藏掉超1或声称严格守恒。
@group(0) @binding(2) var sheen_destination: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_position(id);
    if !pixel_valid(pixel) { return; }
    let uv = (vec2<f32>(pixel) + vec2<f32>(0.5)) / vec2<f32>(params.extent_face_mip.xy);
    let view = vec3<f32>(sqrt(max(0.0, 1.0 - uv.x * uv.x)), 0.0, uv.x);
    let count = params.counts_origin.x;
    var integral = 0.0;
    for (var i = 0u; i < count; i++) {
        let light = sheen_cosine_sample(hammersley(i, count));
        integral += sheen_kernel_weight(view, light, uv.y);
    }
    let raw = integral / f32(count);
    textureStore(sheen_destination, vec2<i32>(pixel), vec4<f32>(clamp(raw, 0.0, 1.0), raw, 0.0, 1.0));
}
