
// 预写的逻辑实例行由原可见目录给出。每一物理片段有独立的组起点和实例步长。
@group(2) @binding(15) var<uniform> group_span: vec4u;
struct WindKey {
    @invariant @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) first_width: vec2u,
}
fn make_key(p: vec3f, draw: u32) -> WindKey {
    let first = group_span.z + (draw - group_span.x) * group_span.y;
    return WindKey(camera_wind_position(p, draw), vec2u(first, group_span.w));
}
@vertex fn vs_key(@location(0) p: vec3f, @builtin(instance_index) slot: u32) -> WindKey {
    return make_key(p, slot);
}
@vertex fn vs_key_visible(@location(0) p: vec3f, @builtin(instance_index) slot: u32) -> WindKey {
    let count = arrayLength(&visible_draw_refs);
    if slot >= count || visible_base.x >= count - slot { return WindKey(culled_position, vec2u(0u, 1u)); }
    return make_key(p, visible_draw_refs[visible_base.x + slot]);
}
@fragment fn fs_key(v: WindKey, @builtin(primitive_index) tri: u32) -> @location(0) vec2u {
    return vec2u(v.first_width.x + tri / v.first_width.y + 1u, tri % v.first_width.y);
}

// 原顶点页提供位置、切线和 UV。draw 查询原矩阵、运动历史和对象 ID，组号仅供像素核对。
@vertex fn vs_replay(input: SceneInput, @location(6) draw: u32) -> ScreenSurfaceOutput {
    var v = surface_vertex(input, draw, source_token(input, draw));
    v.source_motion_draw.z = input.instance_slot + 1u;
    return v;
}
