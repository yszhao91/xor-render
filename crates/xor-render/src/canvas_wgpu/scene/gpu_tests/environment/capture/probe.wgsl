// 只采样真实 Cook 的 Cube view；不替换生产 view，也不重新实现卷积 kernel。
@group(0) @binding(0) var source: texture_cube<f32>;
@group(0) @binding(1) var filtering: sampler;
@group(0) @binding(2) var<storage, read> queries: array<vec4<f32>>;
@vertex fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(p[index], 0.0, 1.0);
}
@fragment fn fragment(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let q = queries[u32(p.x)];
    return textureSampleLevel(source, filtering, q.xyz, q.w);
}

