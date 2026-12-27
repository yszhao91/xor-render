enable primitive_index;
// 独立的静态、单材质不透明合同。局部位置与观察距离均为 m，贴图为线性采样的 sRGB。
struct Vertex { point:vec4f, normal:vec4f, uv:vec4f }
@group(0) @binding(0) var<storage,read> vertices:array<Vertex>;
@group(0) @binding(1) var<storage,read> indices:array<u32>;
@group(0) @binding(2) var albedo:texture_2d<f32>;
@group(0) @binding(3) var albedo_sampler:sampler;
@group(0) @binding(4) var ids:texture_2d<u32>;
@group(0) @binding(5) var points:texture_2d<f32>;
@group(0) @binding(6) var normals:texture_2d<f32>;
@group(0) @binding(7) var colors:texture_2d<f32>;
@group(0) @binding(8) var response:texture_2d<f32>;

struct Interpolated {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) normal:vec3f,
    @location(2) uv:vec2f,
    @location(3) @interpolate(flat) instance:u32,
}
fn vertex(i:u32, instance:u32)->Interpolated {
    let v=vertices[i];
    let delta=vec3f((f32(instance%8u)-3.5)*3.4, -1.7, 7.0+f32(instance/8u)*3.3);
    let p=v.point.xyz+delta;
    return Interpolated(vec4f(p.x*1.125,p.y*2.0,0.1,p.z),p,v.normal.xyz,v.uv.xy,instance);
}
@vertex fn raster(@builtin(vertex_index) i:u32,@builtin(instance_index) j:u32)->Interpolated {
    return vertex(i,j);
}
@vertex fn fullscreen(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(vec2f(f32((i<<1u)&2u),f32(i&2u))*2.0-1.0,0.0,1.0);
}
@fragment fn identity(v:Interpolated,@builtin(primitive_index) primitive:u32)->@location(0) vec2u {
    return vec2u(v.instance+1u,primitive);
}
struct Material {
    @location(0) p:vec4f, @location(1) n:vec4f,
    @location(2) base:vec4f, @location(3) lobes:vec4f,
}
// 同一份贴图、薄片反射、微表面响应。仅比较材质数据流，不模拟项目的天气或 GI。
fn sample_surface(p:vec3f,n:vec3f,uv:vec2f,dx:vec2f,dy:vec2f)->Material {
    let tex=textureSampleGrad(albedo,albedo_sampler,uv,dx,dy);
    return Material(vec4f(p,1.0),vec4f(normalize(n),0.82),tex,vec4f(0.04,1.0,0.0,tex.a));
}
fn shade(m:Material)->vec4f {
    let l=normalize(vec3f(1.0,1.0,-0.5));
    let h=normalize(l-normalize(m.p.xyz));
    let nl=dot(l,m.n.xyz);
    let nh=max(dot(h,m.n.xyz),0.0);
    let a2=pow(m.n.w,4.0);
    let d=(a2-1.0)*nh*nh+1.0;
    let diffuse=m.base.xyz*(0.15*m.lobes.y+max(nl,0.0)+max(-nl,0.0)*m.lobes.w);
    return vec4f((diffuse+vec3f(m.lobes.x*a2/(d*d)*max(nl,0.0)))*m.p.w,1.0);
}
@fragment fn write_four(v:Interpolated)->Material {
    return sample_surface(v.point,v.normal,v.uv,dpdxFine(v.uv),dpdyFine(v.uv));
}
@fragment fn read_four(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let p=vec2i(pos.xy);
    let hit=textureLoad(points,p,0);
    if hit.w==0.0 {discard;}
    return shade(Material(hit,textureLoad(normals,p,0),textureLoad(colors,p,0),textureLoad(response,p,0)));
}
@fragment fn direct(v:Interpolated)->@location(0) vec4f {
    return shade(sample_surface(v.point,v.normal,v.uv,dpdxFine(v.uv),dpdyFine(v.uv)));
}
