// 与base同一相关Smith积分/预过滤owner；A+B不含F0，顶层Fc在调用者仅乘一次。
fn clearcoat_environment_without_f(normal:vec3<f32>,view:vec3<f32>,roughness:f32)->vec3<f32> {
    let no_v=dot(normal,view);let strength=environment.intensity_max_lod_mode.x;
    if environment.intensity_max_lod_mode.z<1.5||strength==0.0||no_v<=0.0{return vec3<f32>(0.0);}
    let r=clamp(roughness,0.04,1.0);
    let dfg=textureSampleLevel(environment_dfg,environment_sampler,vec2<f32>(clamp(no_v,0.0,1.0),(r-0.04)/0.96),0.0).xy;
    let reflected=textureSampleLevel(environment_prefilter,environment_sampler,environment_direction(reflect(-view,normal)),sqrt(r)*environment.intensity_max_lod_mode.y).rgb;
    return strength*reflected*clamp(dfg.x+dfg.y,0.0,1.0);
}
