// 本入口与vs_scene_visible一起组装到生产SceneShader；只绘制真正GPU选出的索引。
struct SeedDepthOutput { @invariant @builtin(position) position: vec4<f32> }
@vertex
fn vs_seed_depth(input: SceneInput) -> SeedDepthOutput {
    // 入口读取builtin标量，再调用load_instance，保留Naga/DX12 instance_index合同。
    let original_draw = visible_draw_refs[visible_base.x + input.instance_slot];
    let instance = load_instance(input, original_draw);
    if instance.valid == 0u || !main_visible(instance.layers, instance.shadow_flags, scene.light_counts.z) { return SeedDepthOutput(vec4<f32>(2.0, 2.0, 2.0, 1.0)); }
    // Game不使用编辑交互保护；Scene/CAD继续排除合法选中/悬停对象。
    if (scene.light_counts.w & 1u) == 0u && u32(instance.normal_1.w) != 0u {
        return SeedDepthOutput(vec4<f32>(2.0, 2.0, 2.0, 1.0));
    }
    return SeedDepthOutput(scene_position(model_matrix(instance), input.position, scene.view_projection).clip);
}
