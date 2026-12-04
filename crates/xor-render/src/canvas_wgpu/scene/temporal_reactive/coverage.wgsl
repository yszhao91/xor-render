// 反应域只覆盖实际排序透明/工具表面，不写普通opaque的反应值。
@fragment fn fs_reactive_surface(input: SceneOutput) -> @location(0) f32 {
    // 与主表面相同的五槽坐标与base alpha；所有导数先于任何discard。
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    let material = load_material(input);
    let sampled = textureSampleGrad(base_color_texture, material_sampler,
        slot_uv(input.uv, 0u), slot_gradient(uv_dx, 0u) * material_sampling.scale_01.xy,
        slot_gradient(uv_dy, 0u) * material_sampling.scale_01.xy);
    let coverage = material_mask_opacity(material, sampled, input.color.a);
    apply_alpha_mask(material, coverage);
    if material.flags.w == -2.0 && !(coverage > 0.0) { discard; }
    return 1.0;
}
@fragment fn fs_reactive_edge(input: SceneOutput) -> @location(0) f32 {
    if !material_slot_valid(input.material_slot) { discard; }
    return 1.0;
}
@fragment fn fs_reactive_highlight(input: SceneOutput) -> @location(0) f32 {
    if !material_slot_valid(input.material_slot) { discard; }
    if is_selected_edge(input) || is_hovered_edge(input) { return 1.0; }
    discard;
    return 0.0;
}
