// Compute与主图FS使用同一个真实线性视深度及slice函数；不从Fragment NDC z推断。
fn local_view_depth(world: vec3<f32>, eye: vec3<f32>, forward: vec3<f32>) -> f32 {
    return dot(forward, world - eye);
}
fn local_depth_index(depth: f32, slice: vec4<f32>, grid: vec4<u32>) -> u32 {
    let clamped = clamp(depth, slice.x, slice.y);
    var mapped = clamped;
    if grid.z == 1u {
        mapped = log2(clamped);
    }
    let coordinate = mapped * slice.z + slice.w;
    return u32(clamp(floor(coordinate), 0.0, f32(grid.x - 1u)));
}
