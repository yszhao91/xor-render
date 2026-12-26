// 两组全精度记录，不从量化深度反投影世界坐标。沿用视图的原点与反向 Z 约定。
@group(1) @binding(0) var visible_hit:texture_2d<f32>;
@group(1) @binding(1) var visible_normal:texture_2d<f32>;
@group(1) @binding(2) var visible_ao:texture_2d<f32>;
@group(1) @binding(3) var visible_material:texture_2d<f32>;
@group(1) @binding(4) var visible_response:texture_2d<f32>;

@vertex fn vs_resolve(@builtin(vertex_index) index:u32)->@builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((index<<1u)&2u),f32(index&2u))*2.0-1.0,0.0,1.0);
}
struct Resolved { @location(0) color:vec4<f32>, @builtin(frag_depth) depth:f32, }
@fragment fn fs_resolve(@builtin(position) pos:vec4<f32>)->Resolved{
    let pixel=vec2<i32>(pos.xy);
    let hit=textureLoad(visible_hit,pixel,0);
    if hit.w==0.0 {discard;}
    let depth=max(hit.w,0.0);
    let n=textureLoad(visible_normal,pixel,0);
    let ao=textureLoad(visible_ao,pixel,0).r;
    let response=textureLoad(visible_response,pixel,0);
    if response.w<0.0 {
        return Resolved(vec4<f32>(encode_hdr(hit.xyz+n.xyz*(n.w*ao)),1.0),depth);
    }
    let color=textureLoad(visible_material,pixel,0);
    var input=SceneOutput();
    input.world_position=hit.xyz;
    let view=view_direction(hit.xyz);
    let normal=n.xyz;
    let roughness=n.w;
    let base=color.xyz;
    let metallic=color.w;
    let occlusion=response.y*ao;
    let optics=SpecularSurface();
    weather_receiver=hit.xyz;
    weather_wetness=response.z;
    let deposited=any(vec3<f32>(scene.weather_surface.zw,scene.weather_light.z)!=vec3<f32>(0.0));
    let shelter=weather_shelter_exposure(hit.xyz,select(2u,3u,deposited));
    weather_sky_visibility=shelter.y;
    ground_exposure=shelter.x;
    // XOR_INDIRECT
    if response.x!=0.0 {
        thin_direct_share=response.w;
        let directional=normalize(-scene.directional_direction.xyz);
        let shadow=response.x*sun_grid_direct(hit.xyz,directional);
        lit+=evaluate_light(base,normal,view,directional,scene.directional_radiance.xyz,
            metallic,roughness,optics)*shadow;
    }
    return Resolved(vec4<f32>(encode_hdr(fog_surface_color(lit,input)),1.0),depth);
}
