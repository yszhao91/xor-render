// 独立entry复用主图位置/对象资格；身份来自冷来源目录，绝不输出GPU slot。
struct ScreenSurfaceOutput {
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tangent: vec4<f32>,
    @location(5) @interpolate(flat) material_slot: u32,
    @location(6) bitangent: vec3<f32>,
    @location(7) @interpolate(flat) interaction_lighting: vec2<u32>,
    @location(8) @interpolate(flat) source_id: u32,
    @location(9) previous_clip: vec4<f32>,
    @location(10) current_clip: vec4<f32>,
    @location(11) @interpolate(flat) motion_valid: u32,
}
fn invalid_surface_vertex() -> ScreenSurfaceOutput {
    return ScreenSurfaceOutput(vec4<f32>(2.0, 2.0, 2.0, 1.0),
        vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0), vec4<f32>(0.0),
        vec4<f32>(0.0), vec4<f32>(1.0, 0.0, 0.0, 1.0), 0u,
        vec3<f32>(0.0, 0.0, -1.0), vec2<u32>(0u), 0u, vec4<f32>(0.0), vec4<f32>(0.0), 0u);
}
fn surface_vertex(input: SceneInput, draw: u32, token: u32) -> ScreenSurfaceOutput {
    let main = scene_vertex(input, draw);
    let motion = source_motion(input, draw);
    return ScreenSurfaceOutput(main.position, main.world_position, main.normal,
        main.uv, main.color, main.tangent, main.material_slot, main.bitangent,
        main.interaction_lighting, token, motion.previous_clip, main.position, motion.valid);
}
