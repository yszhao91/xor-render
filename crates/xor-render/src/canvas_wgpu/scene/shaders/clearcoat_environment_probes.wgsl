// 顶层与base共用局部radiance混合；原coat Fresnel在调用者仅乘一次。
fn clearcoat_environment_without_f(normal:vec3<f32>,view:vec3<f32>,roughness:f32)->vec3<f32> {
    let no_v=dot(normal,view);
    if no_v<=0.0{return vec3<f32>(0.0);}
    let r=clamp(roughness,0.04,1.0);
    let dfg=textureSampleLevel(environment_dfg,environment_sampler,vec2<f32>(clamp(no_v,0.0,1.0),(r-0.04)/0.96),0.0).xy;
    let reflection=reflect(-view,normal);
    var global=vec3<f32>(0.0);
    if environment.intensity_max_lod_mode.z>=1.5&&environment.intensity_max_lod_mode.x>0.0 {
        global=textureSampleLevel(environment_prefilter,environment_sampler,environment_direction(reflection),sqrt(r)*environment.intensity_max_lod_mode.y).rgb*environment.intensity_max_lod_mode.x;
    }
    return probe_specular_radiance(reflection,r,global)*clamp(dfg.x+dfg.y,0.0,1.0);
}
