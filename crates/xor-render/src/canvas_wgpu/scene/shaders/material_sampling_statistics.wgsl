// 288B：原208B尺度/坐标前缀 + 五个16B作者mip域。coord和frame必须保持整数ABI。
struct TextureCoordinates {
    row_x: vec3<f32>, tex_coord: u32,
    row_y: vec3<f32>, normal_frame: u32,
}
struct MaterialSampling {
    scale_01: vec4<f32>, scale_23: vec4<f32>, emissive_scale: vec2<f32>, stats_flags: u32, stats_pad: u32,
    coordinates: array<TextureCoordinates, 5>,
    source_mips:array<vec4<u32>,5>,
}
@group(1) @binding(7) var<uniform> material_sampling: MaterialSampling;
fn material_reads() -> u32 { return material_sampling.stats_pad >> 24u; }
fn slot_uv(uv: vec4<f32>, slot: u32) -> vec2<f32> {
    let m = material_sampling.coordinates[slot];
    let source = select(uv.xy, uv.zw, m.tex_coord == 1u);
    return vec2<f32>(dot(m.row_x.xy, source) + m.row_x.z, dot(m.row_y.xy, source) + m.row_y.z);
}
fn slot_gradient(gradient: vec4<f32>, slot: u32) -> vec2<f32> {
    let m = material_sampling.coordinates[slot];
    let source = select(gradient.xy, gradient.zw, m.tex_coord == 1u);
    return vec2<f32>(dot(m.row_x.xy, source), dot(m.row_y.xy, source));
}
