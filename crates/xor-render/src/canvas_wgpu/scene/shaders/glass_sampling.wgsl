// 128B：保留96B尺度/坐标前缀，追加两个16B作者mip域。
struct GlassSampling {scales:vec4<f32>,uv:array<TextureCoordinates,2>,present:vec4<u32>, source_mips:array<vec4<u32>,2>,}
@group(1) @binding(28) var<uniform> glass_sampling:GlassSampling;
@group(1) @binding(29) var transmission_texture:texture_2d<f32>;
@group(1) @binding(30) var thickness_texture:texture_2d<f32>;
@group(1) @binding(31) var transmission_sampler:sampler;
@group(1) @binding(32) var thickness_sampler:sampler;
fn glass_uv(uv:vec4<f32>,index:u32)->vec2<f32>{let t=glass_sampling.uv[index];let v=select(uv.xy,uv.zw,t.tex_coord==1u);return vec2<f32>(dot(t.row_x.xy,v)+t.row_x.z,dot(t.row_y.xy,v)+t.row_y.z);}
fn glass_gradient(grad:vec4<f32>,index:u32)->vec2<f32>{let t=glass_sampling.uv[index];let v=select(grad.xy,grad.zw,t.tex_coord==1u);return vec2<f32>(dot(t.row_x.xy,v),dot(t.row_y.xy,v));}
// 显式Grad在所有材质权重/Alpha分支之前生成与采样，Storage混标量合法。
fn sample_glass(input:SceneOutput,material:MaterialParams,dx:vec4<f32>,dy:vec4<f32>)->vec2<f32>{
    let factor=textureSampleGrad(transmission_texture,transmission_sampler,glass_uv(input.uv,0u),glass_gradient(dx,0u)*glass_sampling.scales.xy,glass_gradient(dy,0u)*glass_sampling.scales.xy).r;
    let thickness=textureSampleGrad(thickness_texture,thickness_sampler,glass_uv(input.uv,1u),glass_gradient(dx,1u)*glass_sampling.scales.zw,glass_gradient(dy,1u)*glass_sampling.scales.zw).g;
    return vec2<f32>(clamp(material.transmission.x*factor,0.0,1.0),material.transmission.y*thickness);
}
