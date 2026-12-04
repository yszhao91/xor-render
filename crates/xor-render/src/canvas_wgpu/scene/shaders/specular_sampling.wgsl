// 128B：保留96B尺度/坐标前缀，追加两个16B作者mip域。
struct SpecularSampling {scales:vec4<f32>,coordinates:array<TextureCoordinates,2>,flags:vec4<u32>, source_mips:array<vec4<u32>,2>,}
@group(1) @binding(23) var<uniform> specular_sampling:SpecularSampling;
@group(1) @binding(24) var specular_factor_texture:texture_2d<f32>;
@group(1) @binding(25) var specular_color_texture:texture_2d<f32>;
@group(1) @binding(26) var specular_factor_sampler:sampler;
@group(1) @binding(27) var specular_color_sampler:sampler;
fn specular_slot_uv(uv:vec4<f32>,slot:u32)->vec2<f32>{
    let c=specular_sampling.coordinates[slot];let point=select(uv.xy,uv.zw,c.tex_coord==1u);
    return vec2<f32>(dot(c.row_x.xy,point)+c.row_x.z,dot(c.row_y.xy,point)+c.row_y.z);
}
fn specular_slot_gradient(gradient:vec4<f32>,slot:u32)->vec2<f32>{
    let c=specular_sampling.coordinates[slot];let g=select(gradient.xy,gradient.zw,c.tex_coord==1u);
    return vec2<f32>(dot(c.row_x.xy,g),dot(c.row_y.xy,g));
}
fn sample_material_specular_values(input:SceneOutput,material:MaterialParams,dx:vec4<f32>,dy:vec4<f32>)->SpecularValues {
    // explicit quad梯度来自fs_scene、先于Mask discard；不在material scalar非uniform分支内生成。
    let factor=textureSampleGrad(specular_factor_texture,specular_factor_sampler,specular_slot_uv(input.uv,0u),specular_slot_gradient(dx,0u)*specular_sampling.scales.xy,specular_slot_gradient(dy,0u)*specular_sampling.scales.xy).a;
    let color=textureSampleGrad(specular_color_texture,specular_color_sampler,specular_slot_uv(input.uv,1u),specular_slot_gradient(dx,1u)*specular_sampling.scales.zw,specular_slot_gradient(dy,1u)*specular_sampling.scales.zw).rgb;
    return material_specular_values(material,select(1.0,factor,specular_sampling.flags.x!=0u),select(vec3<f32>(1.0),color,specular_sampling.flags.y!=0u));
}
fn sample_material_specular(input:SceneOutput,material:MaterialParams,dx:vec4<f32>,dy:vec4<f32>)->SpecularSurface {
    return specular_surface(sample_material_specular_values(input,material,dx,dy));
}
