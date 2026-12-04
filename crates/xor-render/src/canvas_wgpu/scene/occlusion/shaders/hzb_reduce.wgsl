// Reverse-Z保守min下界；floor尺寸NPOT奇数轴覆盖3child并重叠，不丢最后行/列。
struct Params { source: vec2<u32>, destination_size: vec2<u32>, origin: vec2<u32>, reserved: vec2<u32> }
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var destination: texture_storage_2d<r32float, write>;
@group(0) @binding(2) var<uniform> params: Params;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = params.origin + id.xy;
    if any(p >= params.destination_size) { return; }
    let count = vec2<u32>(select(2u, 3u, params.source.x > 1u && (params.source.x & 1u) != 0u),
                          select(2u, 3u, params.source.y > 1u && (params.source.y & 1u) != 0u));
    var lower = 1.0;
    for (var y = 0u; y < count.y; y++) {
        for (var x = 0u; x < count.x; x++) {
            let child = min(p * 2u + vec2<u32>(x, y), params.source - vec2<u32>(1u));
            lower = min(lower, textureLoad(source, vec2<i32>(child), 0).x);
        }
    }
    textureStore(destination, vec2<i32>(p), vec4<f32>(lower, 0.0, 0.0, 0.0));
}
