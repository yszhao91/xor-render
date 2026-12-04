// 当前相机Reverse-Z Depth32逐像素load；0背景，不使用过滤或主图历史深度。
struct Params { source: vec2<u32>, destination_size: vec2<u32>, origin: vec2<u32>, reserved: vec2<u32> }
@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var destination: texture_storage_2d<r32float, write>;
@group(0) @binding(2) var<uniform> params: Params;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = params.origin + id.xy;
    if any(p >= params.destination_size) { return; }
    let d = textureLoad(depth, vec2<i32>(p), 0);
    var lower = 0.0;
    if d >= bitcast<f32>(0x00800000u) && d <= 1.0 {
        // WGSL允许FTZ。零/子正规/无效输入统一向0，绝不造出正深度遮挡下界。
        lower = d;
    }
    textureStore(destination, vec2<i32>(p), vec4<f32>(lower, 0.0, 0.0, 0.0));
}
