// 256B由唯一提交participant晚填；不在encode时猜旧slot/pose/atlas。
struct TemporalAaView {
    previous_raster_view_projection: mat4x4<f32>,
    current_inverse_raster_view_projection: mat4x4<f32>,
    current_rect: vec4<f32>,
    previous_rect: vec4<f32>,
    current_host: vec4<f32>,
    previous_host: vec4<f32>,
    previous_depth_params: vec4<f32>,
    flags: vec4<u32>,
    jitter: vec4<f32>,
    response: vec4<f32>,
}
@group(0) @binding(0) var current_color: texture_2d<f32>;
@group(0) @binding(1) var current_depth: texture_2d<f32>;
@group(0) @binding(2) var current_id: texture_2d<u32>;
@group(0) @binding(3) var current_motion: texture_2d<f32>;
@group(0) @binding(4) var predicted_depth: texture_2d<f32>;
@group(0) @binding(5) var previous_color: texture_2d<f32>;
@group(0) @binding(6) var previous_depth: texture_2d<f32>;
@group(0) @binding(7) var previous_id: texture_2d<u32>;
@group(0) @binding(8) var reactive_mask: texture_2d<f32>;
// 历史颜色包含上帧Blend/工具覆盖；必须读取同一submitted票据的旧遮罩。
@group(0) @binding(9) var previous_reactive: texture_2d<f32>;
@group(0) @binding(10) var<uniform> taa: TemporalAaView;

@vertex fn vs_temporal_aa(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - vec2<f32>(1.0), 0.0, 1.0);
}
fn finite(value: f32) -> bool {
    return value == value && abs(value) <= 3.402823466e38;
}
fn finite2(value: vec2<f32>) -> bool { return finite(value.x) && finite(value.y); }
fn finite3(value: vec3<f32>) -> bool {
    return finite(value.x) && finite(value.y) && finite(value.z);
}
fn current_pixel(pixel: vec2<i32>) -> vec2<i32> {
    return clamp(pixel, vec2<i32>(taa.current_rect.xy),
        vec2<i32>(taa.current_rect.xy + taa.current_rect.zw) - vec2<i32>(1));
}
fn previous_pixel(pixel: vec2<i32>) -> vec2<i32> {
    return clamp(pixel, vec2<i32>(taa.previous_rect.xy),
        vec2<i32>(taa.previous_rect.xy + taa.previous_rect.zw) - vec2<i32>(1));
}
fn local_uv(position: vec2<f32>) -> vec2<f32> {
    return (position - taa.current_rect.xy) / taa.current_rect.zw;
}
fn in_view(uv: vec2<f32>) -> bool {
    return finite2(uv) && all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
}
fn view_depth(reverse_depth: f32) -> f32 {
    let near = taa.previous_depth_params.x;
    let far = taa.previous_depth_params.y;
    if taa.previous_depth_params.z > 0.5 { return far - reverse_depth * (far - near); }
    // 不先near*far，避免大far合法输入在f32产生Inf。
    return near / (reverse_depth + (near / far) * (1.0 - reverse_depth));
}
fn ycocg(rgb: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(rgb, vec3<f32>(0.25, 0.5, 0.25)),
        (rgb.r - rgb.b) * 0.5, dot(rgb, vec3<f32>(-0.25, 0.5, -0.25)));
}
fn rgb(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(color.x + color.y - color.z, color.x + color.z, color.x - color.y - color.z);
}
