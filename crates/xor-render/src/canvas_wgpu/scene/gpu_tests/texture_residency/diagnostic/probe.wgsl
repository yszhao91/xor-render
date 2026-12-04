// 诊断只使用原生产五槽/48B声明；固定公开导数，不调用隐式LOD或discard。
struct E52ProbeInput { uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, }
__INPUTS__

fn e52_slot_dimensions(slot: u32) -> vec4<u32> {
    switch slot {
        case 0u: { return vec4<u32>(textureDimensions(base_color_texture, 0), textureNumLevels(base_color_texture), slot); }
        case 1u: { return vec4<u32>(textureDimensions(normal_texture, 0), textureNumLevels(normal_texture), slot); }
        case 2u: { return vec4<u32>(textureDimensions(metallic_roughness_texture, 0), textureNumLevels(metallic_roughness_texture), slot); }
        case 3u: { return vec4<u32>(textureDimensions(occlusion_texture, 0), textureNumLevels(occlusion_texture), slot); }
        default: { return vec4<u32>(textureDimensions(emissive_texture, 0), textureNumLevels(emissive_texture), slot); }
    }
}
fn e52_slot_scale(slot: u32) -> vec2<f32> {
    switch slot {
        case 0u: { return material_sampling.scale_01.xy; }
        case 1u: { return material_sampling.scale_01.zw; }
        case 2u: { return material_sampling.scale_23.xy; }
        case 3u: { return material_sampling.scale_23.zw; }
        default: { return material_sampling.scale_4_pad.xy; }
    }
}
fn e52_level(slot: u32, uv: vec2<f32>, level: f32) -> vec4<f32> {
    switch slot {
        case 0u: { return textureSampleLevel(base_color_texture, material_sampler, uv, level); }
        case 1u: { return textureSampleLevel(normal_texture, material_sampler, uv, level); }
        case 2u: { return textureSampleLevel(metallic_roughness_texture, material_sampler, uv, level); }
        case 3u: { return textureSampleLevel(occlusion_texture, material_sampler, uv, level); }
        default: { return textureSampleLevel(emissive_texture, material_sampler, uv, level); }
    }
}
fn e52_grad(slot: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    switch slot {
        case 0u: { return textureSampleGrad(base_color_texture, material_sampler, uv, dx, dy); }
        case 1u: { return textureSampleGrad(normal_texture, material_sampler, uv, dx, dy); }
        case 2u: { return textureSampleGrad(metallic_roughness_texture, material_sampler, uv, dx, dy); }
        case 3u: { return textureSampleGrad(occlusion_texture, material_sampler, uv, dx, dy); }
        default: { return textureSampleGrad(emissive_texture, material_sampler, uv, dx, dy); }
    }
}
@fragment fn e52_sampling_domain(@builtin(position) p: vec4<f32>) -> @location(0) vec4<u32> {
    let slot = u32(p.x);
    let row = u32(p.y);
    if row == 0u { return e52_slot_dimensions(slot); }
    if row == 1u {
        if slot == 0u { return bitcast<vec4<u32>>(material_sampling.scale_01); }
        if slot == 1u { return bitcast<vec4<u32>>(material_sampling.scale_23); }
        if slot == 2u { return bitcast<vec4<u32>>(material_sampling.scale_4_pad); }
        return vec4<u32>(0u);
    }
    let input = E52_INPUTS[(row - 2u) / 10u];
    let scale = e52_slot_scale(slot);
    let dx = input.dx * scale;
    let dy = input.dy * scale;
    let mode = (row - 2u) % 10u;
    if mode == 0u { return bitcast<vec4<u32>>(vec4<f32>(input.uv, input.dx)); }
    if mode == 1u { return bitcast<vec4<u32>>(vec4<f32>(input.dy, scale)); }
    if mode == 2u { return bitcast<vec4<u32>>(vec4<f32>(dx, dy)); }
    if mode == 3u { return bitcast<vec4<u32>>(e52_level(slot, input.uv, 0.0)); }
    if mode == 4u { return bitcast<vec4<u32>>(e52_level(slot, input.uv, 0.5)); }
    if mode == 5u { return bitcast<vec4<u32>>(e52_level(slot, input.uv, 1.0)); }
    if mode == 6u { return bitcast<vec4<u32>>(e52_level(slot, input.uv, 2.0)); }
    let scaled = e52_grad(slot, input.uv, dx, dy);
    if mode == 7u { return bitcast<vec4<u32>>(scaled); }
    let raw = e52_grad(slot, input.uv, input.dx, input.dy);
    if mode == 8u { return bitcast<vec4<u32>>(raw); }
    // 原Mask示例alpha因子均1；保留GPU比较位，不从最终HDR猜覆盖。
    return vec4<u32>(bitcast<u32>(scaled.a), bitcast<u32>(raw.a),
        select(0u, 1u, scaled.a >= 0.55), select(0u, 1u, raw.a >= 0.55));
}
