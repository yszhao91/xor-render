// KHR_materials_clearcoat：1.5 IOR白镜面顶层，视角F只在层权重出现一次。
struct ClearcoatSurface {normal:vec3<f32>,roughness:f32,weight:f32,attenuation:f32,}
fn sample_clearcoat(input:SceneOutput,material:MaterialParams,front:bool,uv_dx:vec4<f32>,uv_dy:vec4<f32>,world_dx:vec3<f32>,world_dy:vec3<f32>,geometric_variance:f32,view:vec3<f32>)->ClearcoatSurface {
    // 全部quad导数已经由fs_scene在任何material/discard分支之前生成。
    // 禁用作者层走精确旧基图路径，不以缺normal或scale0代替禁层。
    if material.coat.x==0.0 {return ClearcoatSurface(vec3<f32>(0.0),0.04,0.0,1.0);}
    let factor=textureSampleGrad(coat_factor_texture,coat_factor_sampler,coat_slot_uv(input.uv,0u),coat_slot_gradient(uv_dx,0u)*coat_sampling.factor_roughness_scale.xy,coat_slot_gradient(uv_dy,0u)*coat_sampling.factor_roughness_scale.xy).r;
    let roughness=textureSampleGrad(coat_roughness_texture,coat_roughness_sampler,coat_slot_uv(input.uv,1u),coat_slot_gradient(uv_dx,1u)*coat_sampling.factor_roughness_scale.zw,coat_slot_gradient(uv_dy,1u)*coat_sampling.factor_roughness_scale.zw).g;
    let normal=coat_normal_and_frame(input,material,front,coat_slot_gradient(uv_dx,2u),coat_slot_gradient(uv_dy,2u),world_dx,world_dy);
    let variance=coat_texture_normal_variance(input,material,normal,coat_slot_gradient(uv_dx,2u),coat_slot_gradient(uv_dy,2u));
    let r=filtered_specular_roughness(clamp(material.coat.y*roughness,0.04,1.0),geometric_variance+variance);
    let c=clamp(material.coat.x*factor,0.0,1.0);
    let f=0.04+0.96*pow(1.0-clamp(abs(dot(normal.normal,view)),0.0,1.0),5.0);
    let weight=c*f;
    return ClearcoatSurface(normal.normal,r,weight,1.0-weight);
}
fn clearcoat_light_without_f(normal:vec3<f32>,view:vec3<f32>,light:vec3<f32>,radiance:vec3<f32>,roughness:f32)->vec3<f32> {
    let no_l=clamp(dot(normal,light),0.0,1.0);let no_v=clamp(dot(normal,view),0.0,1.0);
    if no_l==0.0||no_v==0.0{return vec3<f32>(0.0);}
    return distribution_ggx(normal,unit_direction(view+light),roughness)*visibility_times_cosine(no_v,no_l,roughness)*radiance;
}
fn layered_light(base:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,light:vec3<f32>,radiance:vec3<f32>,metallic:f32,roughness:f32,optics:SpecularSurface,coat:ClearcoatSurface)->vec3<f32> {
    let under=evaluate_light(base,normal,view,light,radiance,metallic,roughness,optics);
    if coat.weight==0.0{return under;}
    // base的NoL/NoV拒绝只影响base，不能漏掉独立coat normal可见的镜面。
    return under*coat.attenuation+coat.weight*clearcoat_light_without_f(coat.normal,view,light,radiance,coat.roughness);
}
fn layered_environment(base:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,metallic:f32,roughness:f32,occlusion:f32,optics:SpecularSurface,coat:ClearcoatSurface)->vec3<f32> {
    let under=indirect_environment(base,normal,view,metallic,roughness,occlusion,optics);
    if coat.weight==0.0{return under;}
    return under*coat.attenuation+coat.weight*clearcoat_environment_without_f(coat.normal,view,coat.roughness)*occlusion;
}
