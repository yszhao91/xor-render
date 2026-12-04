// 176B：保留128B尺度/坐标前缀，追加三个16B作者mip域。
struct SurfaceLayerSampling {scale0:vec4<f32>,scale1:vec2<f32>,flags:u32,pad:u32,coordinates:array<TextureCoordinates,3>, source_mips:array<vec4<u32>,3>,}
@group(1) @binding(33) var<uniform> surface_sampling:SurfaceLayerSampling;
@group(1) @binding(34) var anisotropy_texture:texture_2d<f32>;
@group(1) @binding(35) var sheen_color_texture:texture_2d<f32>;
@group(1) @binding(36) var sheen_roughness_texture:texture_2d<f32>;
@group(1) @binding(37) var anisotropy_sampler:sampler;
@group(1) @binding(38) var sheen_color_sampler:sampler;
@group(1) @binding(39) var sheen_roughness_sampler:sampler;
fn surface_slot_uv(uv:vec4<f32>,i:u32)->vec2<f32>{
    let m=surface_sampling.coordinates[i];let p=select(uv.xy,uv.zw,m.tex_coord==1u);
    return vec2(dot(m.row_x.xy,p)+m.row_x.z,dot(m.row_y.xy,p)+m.row_y.z);
}
fn surface_slot_gradient(g:vec4<f32>,i:u32)->vec2<f32>{
    let m=surface_sampling.coordinates[i];let p=select(g.xy,g.zw,m.tex_coord==1u);
    return vec2(dot(m.row_x.xy,p),dot(m.row_y.xy,p));
}
struct SurfaceLobes {t:vec3<f32>,strength:f32,b:vec3<f32>,sheen_roughness:f32,sheen:vec3<f32>,}
// private是每fragment独立状态，局部灯/coat/玻璃复用同次采样，不建第二材质authority。
var<private> surface_lobes:SurfaceLobes;
fn sample_surface_lobes(input:SceneOutput,material:MaterialParams,front:bool,normal:vec3<f32>,dx:vec4<f32>,dy:vec4<f32>,px:vec3<f32>,py:vec3<f32>)->SurfaceLobes {
    // 所有UV/world导数由fs入口在任意row分支或discard前生成；这里只显式Grad采样。
    let a=textureSampleGrad(anisotropy_texture,anisotropy_sampler,surface_slot_uv(input.uv,0u),surface_slot_gradient(dx,0u)*surface_sampling.scale0.xy,surface_slot_gradient(dy,0u)*surface_sampling.scale0.xy);
    let color=textureSampleGrad(sheen_color_texture,sheen_color_sampler,surface_slot_uv(input.uv,1u),surface_slot_gradient(dx,1u)*surface_sampling.scale0.zw,surface_slot_gradient(dy,1u)*surface_sampling.scale0.zw).rgb;
    let sr=textureSampleGrad(sheen_roughness_texture,sheen_roughness_sampler,surface_slot_uv(input.uv,2u),surface_slot_gradient(dx,2u)*surface_sampling.scale1,surface_slot_gradient(dy,2u)*surface_sampling.scale1).a;
    var direction=vec2(1.0,0.0);var strength=material.anisotropy.x;
    if (surface_sampling.flags & 1u)!=0u {direction=a.rg*2.0-1.0;strength*=a.b;}
    let m=max(abs(direction.x),abs(direction.y));
    if m==0.0 {direction=vec2(1.0,0.0);} else {direction=normalize(direction/m);}
    direction=vec2(material.anisotropy.y*direction.x-material.anisotropy.z*direction.y,material.anisotropy.z*direction.x+material.anisotropy.y*direction.y);
    let frame=anisotropy_frame(input,material,front,normal,slot_gradient(dx,1u),slot_gradient(dy,1u),px,py);
    let raw=frame[0]*direction.x+frame[1]*direction.y;
    let t=stable_normalize(raw-normal*dot(raw,normal),frame[0]);
    let sign=select(-1.0,1.0,dot(cross(normal,frame[0]),frame[1])>=0.0);
    let b=cross(normal,t)*sign;
    return SurfaceLobes(t,clamp(strength,0.0,1.0),b,clamp(material.sheen.w*sr,0.0,1.0),material.sheen.rgb*color*sheen_ready_weight());
}
