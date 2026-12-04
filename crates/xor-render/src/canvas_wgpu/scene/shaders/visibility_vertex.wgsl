// group3供主图或独立阴影各自的真实引用目录；两个生产者绝不共用输出。
@group(3) @binding(0) var<storage, read> visible_draw_refs: array<u32>;
@group(3) @binding(1) var<uniform> visible_base: vec4<u32>;
@vertex
fn vs_scene_visible(input: SceneInput) -> SceneOutput {
    let draw = visible_draw_refs[visible_base.x + input.instance_slot];
    return scene_vertex(input, draw);
}

@vertex
fn vs_shadow_visible(input: SceneInput) -> @builtin(position) vec4<f32> {
    let draw = visible_draw_refs[visible_base.x + input.instance_slot];
    return shadow_vertex(input, draw);
}

@vertex
fn vs_shadow_mask_visible(input: SceneInput) -> ShadowMaskOutput {
    let draw = visible_draw_refs[visible_base.x + input.instance_slot];
    return shadow_mask_vertex(input, draw);
}
