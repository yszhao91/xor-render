// 同一304B packet、两个实际Ready纹理与原DFG；未Ready不读候选，权重退回global。
@group(2) @binding(13) var reflection_probe_0:texture_cube<f32>;
@group(2) @binding(14) var reflection_probe_1:texture_cube<f32>;
var<private> probe_surface_position:vec3<f32>;
var<private> probe_surface_layers:u32;
fn probe_specular_radiance(reflection:vec3<f32>,roughness:f32,global:vec3<f32>)->vec3<f32> {
    if (scene.light_counts.w&4u)!=0u{return global;}
    let a=probe_direction(environment.probes[0],probe_surface_position,reflection,probe_surface_layers);
    let b=probe_direction(environment.probes[1],probe_surface_position,reflection,probe_surface_layers);
    let sum=a.confidence+b.confidence;
    let denominator=max(1.0,sum);
    var radiance=global*(1.0-min(1.0,sum));
    if a.confidence>0.0 {
        let row=environment.probes[0];
        radiance+=textureSampleLevel(reflection_probe_0,environment_sampler,a.direction,sqrt(roughness)*row.intensity_max_lod.y).rgb*(row.intensity_max_lod.x*a.confidence/denominator);
    }
    if b.confidence>0.0 {
        let row=environment.probes[1];
        radiance+=textureSampleLevel(reflection_probe_1,environment_sampler,b.direction,sqrt(roughness)*row.intensity_max_lod.y).rgb*(row.intensity_max_lod.x*b.confidence/denominator);
    }
    return radiance;
}
