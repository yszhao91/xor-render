// 原64B偏移保持；此源只用于有真实指定HDR探针需求的Main族。
struct EnvironmentParameters {
    world_to_environment_x:vec4<f32>,
    world_to_environment_y:vec4<f32>,
    world_to_environment_z:vec4<f32>,
    intensity_max_lod_mode:vec4<f32>,
    probe_header:vec4<u32>,
    probes:array<ReflectionProbeRow,2>,
}
@group(2) @binding(2) var environment_diffuse:texture_cube<f32>;
@group(2) @binding(3) var environment_prefilter:texture_cube<f32>;
@group(2) @binding(4) var environment_dfg:texture_2d<f32>;
@group(2) @binding(5) var environment_sampler:sampler;
@group(2) @binding(6) var<uniform> environment:EnvironmentParameters;
fn environment_direction(direction:vec3<f32>)->vec3<f32> {
    return vec3<f32>(dot(environment.world_to_environment_x.xyz,direction),dot(environment.world_to_environment_y.xyz,direction),dot(environment.world_to_environment_z.xyz,direction));
}
fn indirect_environment(base:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,metallic:f32,roughness:f32,occlusion:f32,optics:SpecularSurface)->vec3<f32> {
    let reflectance=physical_reflectance(base);
    let mode=environment.intensity_max_lod_mode.z;
    let strength=environment.intensity_max_lod_mode.x;
    let no_v=dot(normal,view);
    var preview=vec3<f32>(0.0);
    if mode<0.5 {preview=reflectance*(0.035+0.035*max(normal.y,0.0))*(1.0-metallic)*occlusion;}
    if no_v<=0.0{return preview;}
    let r=clamp(roughness,0.04,1.0);
    let dfg=textureSampleLevel(environment_dfg,environment_sampler,vec2<f32>(clamp(no_v,0.0,1.0),(r-0.04)/0.96),0.0).xy;
    let f0=mix(vec3<f32>(0.04),reflectance,metallic);
    var energy=clamp(f0*dfg.x+vec3<f32>(dfg.y),vec3<f32>(0.0),vec3<f32>(1.0));
    var diffuse_weight=(vec3<f32>(1.0)-energy)*(1.0-metallic);
    if optics.enabled {
        let dielectric=clamp(optics.f0*dfg.x+optics.f90*dfg.y,vec3<f32>(0.0),vec3<f32>(1.0));
        let metal=clamp(reflectance*dfg.x+vec3<f32>(dfg.y),vec3<f32>(0.0),vec3<f32>(1.0));
        energy=mix(dielectric,metal,metallic);
        diffuse_weight=vec3<f32>((1.0-largest_specular(dielectric))*(1.0-metallic));
    }
    var diffuse=vec3<f32>(0.0);
    var global=vec3<f32>(0.0);
    let reflection = reflect(-view, normal);
    // 探针权重替换对应份额的全局天空反射，同一区域只累计一次镜面辐亮度。
    if mode<0.5 && scene.sky_moon.w>0.0 {
        preview=vec3<f32>(0.0);
        diffuse=weather_diffuse_radiance(normal);
        global=weather_reflected_radiance(reflection,r);
    }
    if mode>=1.5&&strength>0.0 {
        diffuse=textureSampleLevel(environment_diffuse,environment_sampler,environment_direction(normal),0.0).rgb*strength;
        global=textureSampleLevel(environment_prefilter,environment_sampler,environment_direction(reflection),sqrt(r)*environment.intensity_max_lod_mode.y).rgb*strength;
    }
    let specular=probe_specular_radiance(reflection,r,global);
    return preview+(specular*energy+diffuse*diffuse_weight*reflectance)*occlusion;
}
