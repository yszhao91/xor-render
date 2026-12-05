// 176B：保留128B尺度/坐标前缀，追加三个16B作者mip域。
struct CoatSampling {
    factor_roughness_scale:vec4<f32>, normal_scale:vec2<f32>, stats_flags:u32, pad:u32,
    coordinates:array<TextureCoordinates,3>,
    source_mips:array<vec4<u32>,3>,
}
@group(1) @binding(14) var<uniform> coat_sampling:CoatSampling;
@group(1) @binding(15) var coat_factor_texture:texture_2d<f32>;
@group(1) @binding(16) var coat_roughness_texture:texture_2d<f32>;
@group(1) @binding(17) var coat_normal_texture:texture_2d<f32>;
@group(1) @binding(18) var coat_factor_sampler:sampler;
@group(1) @binding(19) var coat_roughness_sampler:sampler;
@group(1) @binding(20) var coat_normal_sampler:sampler;
fn coat_slot_uv(uv:vec4<f32>,slot:u32)->vec2<f32> {
    let m=coat_sampling.coordinates[slot];let source=select(uv.xy,uv.zw,m.tex_coord==1u);
    return vec2<f32>(dot(m.row_x.xy,source)+m.row_x.z,dot(m.row_y.xy,source)+m.row_y.z);
}
fn coat_slot_gradient(gradient:vec4<f32>,slot:u32)->vec2<f32> {
    let m=coat_sampling.coordinates[slot];let source=select(gradient.xy,gradient.zw,m.tex_coord==1u);
    return vec2<f32>(dot(m.row_x.xy,source),dot(m.row_y.xy,source));
}
