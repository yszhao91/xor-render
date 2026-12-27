
// 以原位置、实例可见目录及原投影函数计算深度，局部与方向光沿用各自的矩阵和图层检查。
fn packed_wind_caster(position: vec3<f32>, draw: u32) -> vec4<f32> {
    var input: SceneInput;
    input.position = position;
    return shadow_vertex(input, draw);
}
@vertex fn vs_packed_shadow(@location(0) position: vec3<f32>, @builtin(instance_index) slot: u32)
    -> @builtin(position) vec4<f32> {
    return packed_wind_caster(position, slot);
}
@vertex fn vs_packed_shadow_visible(@location(0) position: vec3<f32>, @builtin(instance_index) slot: u32)
    -> @builtin(position) vec4<f32> {
    let draw = visible_draw_refs[visible_base.x + slot];
    return packed_wind_caster(position, draw);
}
