// 材质参数ABI2：flags.w=-1 Opaque，非负Mask阈值，-2为独立排序Blend。
// 所有隐式导数/纹理读取必须在主图discard前完成，剪裁不替代Blend排序。
fn material_mask_opacity(material: MaterialParams, sampled: vec4<f32>, vertex_alpha: f32) -> f32 {
    return hard_mask_opacity(vertex_alpha, material.base_color.a, sampled.a);
}

fn apply_alpha_mask(material: MaterialParams, alpha: f32) {
    if hard_mask_discards(alpha, material.flags.w) { discard; }
}

struct ShadowMaskOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec4<f32>,
    @location(1) alpha: f32,
    @location(2) @interpolate(flat) material_slot: u32,
}

@vertex
fn vs_shadow_mask(input: SceneInput) -> ShadowMaskOutput {
    return shadow_mask_vertex(input, input.instance_slot);
}

fn shadow_mask_vertex(input: SceneInput, instance_slot: u32) -> ShadowMaskOutput {
    // builtin必须先读取并标量传递，保持DX12 first_instance补偿。
    let instance = load_instance(input, instance_slot);
    // 投射与照明独立：不受光的物件仍可给该方向灯投影。
    if instance.valid == 0u || !shadow_visible(instance.layers, instance.lighting_layers,
        instance.shadow_flags, scene.light_counts.z, scene.directional_radiance.mask) {
        return ShadowMaskOutput(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec4<f32>(0.0), 0.0, 0u);
    }
    return ShadowMaskOutput(shadow_position(model_matrix(instance), input.position), input.uv, input.color.a * instance.tint.a,
        instance.material_slot);
}

@fragment
fn fs_shadow_mask(input: ShadowMaskOutput) {
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    let material = load_material_slot(input.material_slot);
    let shadow_sample = textureSampleGrad(base_color_texture, material_sampler, slot_uv(input.uv, 0u),
        slot_gradient(uv_dx, 0u) * material_sampling.scale_01.xy, slot_gradient(uv_dy, 0u) * material_sampling.scale_01.xy);
    let coverage = material_mask_opacity(material, shadow_sample, input.alpha);
    apply_alpha_mask(material, coverage);
}
