// 无作者HDR源的动态天空使用同一半球辐亮度。GGX低频反射与Lambert分配同一份能量，
// 光滑湿面也能看到云天。带真实HDR源的路径继续由预过滤Cube与DFG负责。
// 各片元初始为零；玻璃族按厚度材质的实际采样改写，天空漫射与原背景透射共用一份能量。
var<private> glass_diffuse_transmission:f32;
fn weather_reflected_radiance(reflected:vec3<f32>,roughness:f32)->vec3<f32> {
    let width=max(0.025,roughness*roughness);
    let sky=sky_upper_radiance(mix(max(reflected.y,0.0),2.0/3.0,roughness*roughness));
    return mix(sky*vec3<f32>(0.16,0.13,0.10),sky,smoothstep(-width,width,reflected.y));
}
fn weather_indirect_lighting(base:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,metallic:f32,
    roughness:f32,occlusion:f32,optics:SpecularSurface)->vec3<f32> {
    let reflectance=physical_reflectance(base);
    let f0=mix(select(vec3<f32>(0.04),optics.f0,optics.enabled),reflectance,metallic);
    let f90=mix(select(vec3<f32>(1.0),optics.f90,optics.enabled),vec3<f32>(1.0),metallic);
    let nv=clamp(dot(normal,view),0.0,1.0);
    let fresnel=f0+(max(f0,f90*(1.0-roughness))-f0)*pow(1.0-nv,5.0);
    let reflection=weather_reflected_radiance(reflect(-view,normal),roughness);
    let diffuse=reflectance*(1.0-metallic)*(vec3<f32>(1.0)-fresnel)*sky_ambient(normal);
    return (diffuse*(1.0-glass_diffuse_transmission)+fresnel*reflection)*occlusion;
}
