struct GlassView {rect:vec4<u32>,extent_mips_flags:vec4<u32>,}
struct GlassDraw {inverse_0:vec4<f32>,inverse_1:vec4<f32>,inverse_2:vec4<f32>,flags:vec4<u32>,}
@group(3) @binding(0) var opaque_color:texture_2d<f32>;
@group(3) @binding(1) var opaque_depth:texture_2d<f32>;
@group(3) @binding(2) var opaque_sampler:sampler;
@group(3) @binding(3) var<uniform> glass_view:GlassView;
@group(3) @binding(4) var<uniform> glass_draw:GlassDraw;
fn glass_length(v:vec3<f32>)->f32{let s=max(max(abs(v.x),abs(v.y)),abs(v.z));if s==0.0{return 0.0;}return s*length(v/s);}
// 先缩放逆矩阵避免中间平方/点积溢出；不可表达的极端距离按最大有限距离吸收，出口回退当前opaque像素。
fn glass_path(direction:vec3<f32>,thickness:f32)->f32{if thickness==0.0{return 0.0;}let metric=mat3x3<f32>(glass_draw.inverse_0.xyz,glass_draw.inverse_1.xyz,glass_draw.inverse_2.xyz);let magnitude=max(max(max(abs(metric[0].x),abs(metric[0].y)),max(abs(metric[0].z),abs(metric[1].x))),max(max(abs(metric[1].y),abs(metric[1].z)),max(max(abs(metric[2].x),abs(metric[2].y)),abs(metric[2].z))));if glass_draw.flags.x==0u||magnitude==0.0{return 0.0;}let scale=length(mat3x3<f32>(metric[0]/magnitude,metric[1]/magnitude,metric[2]/magnitude)*direction);if scale==0.0{return 0.0;}return min((thickness/magnitude)/scale,3.402823466e38);}
fn beer_channel(color:f32,exponent:f32)->f32{if exponent<=0.0||color==1.0{return 1.0;}if color==0.0{return 0.0;}return exp(log(color)*exponent);}
fn glass_beer(material:MaterialParams,path:f32)->vec3<f32>{if path<=0.0||material.attenuation.w==0.0{return vec3<f32>(1.0);}let exponent=path/material.attenuation.w;return vec3<f32>(beer_channel(material.attenuation.x,exponent),beer_channel(material.attenuation.y,exponent),beer_channel(material.attenuation.z,exponent));}
fn screen_transmission(input:SceneOutput,material:MaterialParams,normal:vec3<f32>,view:vec3<f32>,base:vec3<f32>,metallic:f32,roughness:f32,optics:SpecularSurface,glass:vec2<f32>)->vec3<f32>{
    // IOR0按Fresnel独立权重保留，方向退为入射方向，先分支避免1/0。
    var direction=-view;
    if material.optics.x>=1.0 {direction=refract(-view,normal,1.0/material.optics.x);}
    if dot(direction,direction)==0.0 {return vec3<f32>(0.0);}
    direction=unit_direction(direction);let path=glass_path(direction,glass.y);
    let rect=vec4<f32>(glass_view.rect);let fallback=(input.position.xy-rect.xy)/rect.zw;
    let clip=scene.view_projection*vec4<f32>(input.world_position+direction*path,1.0);
    var uv=fallback;
    if clip.w>0.0 {let q=clip.xyz/clip.w;let proposed=vec2<f32>(0.5*q.x+0.5,0.5-0.5*q.y);
        if all(proposed>=vec2<f32>(0.0))&&all(proposed<=vec2<f32>(1.0))&&q.z>=0.0&&q.z<=1.0 {
            let pixel=min(vec2<u32>(proposed*vec2<f32>(glass_view.extent_mips_flags.xy)),glass_view.extent_mips_flags.xy-vec2<u32>(1u));
            // Reverse-Z更大值在前，前景不能伪装成折射exit之后背景。
            if textureLoad(opaque_depth,vec2<i32>(pixel),0).r<=q.z+0.00001 {uv=proposed;}
        }
    }
    // 先限制半区间再倍增；等价保持[0,1]，合法极大IOR不产生中间无穷。
    let eta_adjusted=roughness*(clamp(material.optics.x-1.0,0.0,0.5)*2.0);
    let lod=clamp(log2(f32(glass_view.extent_mips_flags.x))*eta_adjusted,0.0,f32(glass_view.extent_mips_flags.z));
    let background=(textureSampleLevel(opaque_color,opaque_sampler,uv,lod).rgb/HDR_STORAGE_SCALE);
    var scatter=vec3<f32>(0.0);
    if (input.interaction_lighting.x&4u)==0u {scatter=height_fog(input.world_position).scattering;}
    return (background-scatter)*base*glass_beer(material,path)*glass_diffuse_energy(normal,view,roughness,optics)*(1.0-metallic)*glass.x;
}
