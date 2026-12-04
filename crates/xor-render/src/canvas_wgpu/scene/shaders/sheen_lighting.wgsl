// 同chosen Charlie D/V与真实E表；Sheen在MR上、coat下，emission不额外衰减。
@group(2) @binding(8) var sheen_environment:texture_cube<f32>;
@group(2) @binding(9) var sheen_energy:texture_2d<f32>;
fn sheen_ready_weight()->f32{return select(0.0,1.0,textureDimensions(sheen_energy).x==128u);}
fn actual_sheen_energy(nv:f32,r:f32)->f32 {
    return textureSampleLevel(sheen_energy,environment_sampler,sheen_energy_uv(clamp(nv,0.0,1.0),r),0.0).r;
}
fn sheen_base_scale(nv:f32)->f32 {
    return 1.0-largest_specular(surface_lobes.sheen)*actual_sheen_energy(nv,surface_lobes.sheen_roughness);
}
fn sheen_direct(under:vec3<f32>,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,radiance:vec3<f32>)->vec3<f32> {
    if largest_specular(surface_lobes.sheen)==0.0{return under;}
    let nv=clamp(dot(n,v),0.0,1.0);let nl=clamp(dot(n,l),0.0,1.0);
    if nv<=0.0||nl<=0.0{return under;}
    let h=unit_direction(v+l);let nh=clamp(dot(n,h),0.0,1.0);let r=surface_lobes.sheen_roughness;
    let scale=min(sheen_base_scale(nv),sheen_base_scale(nl));
    return under*scale+surface_lobes.sheen*sheen_distribution(nh,r)*sheen_visibility(nv,nl,r)*nl*radiance;
}
fn sheen_indirect(under:vec3<f32>,n:vec3<f32>,v:vec3<f32>,occlusion:f32)->vec3<f32> {
    if largest_specular(surface_lobes.sheen)==0.0{return under;}
    let nv=clamp(dot(n,v),0.0,1.0);
    if nv<=0.0{return under;}
    let energy=actual_sheen_energy(nv,surface_lobes.sheen_roughness);
    var added=vec3(0.0);
    if environment.intensity_max_lod_mode.z>1.5 {
        let light=textureSampleLevel(sheen_environment,environment_sampler,environment_direction(reflect(-v,n)),sheen_prefilter_lod(surface_lobes.sheen_roughness)).rgb;
        added=light*surface_lobes.sheen*energy*environment.intensity_max_lod_mode.x*occlusion;
    }
    return under*(1.0-largest_specular(surface_lobes.sheen)*energy)+added;
}
