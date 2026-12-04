// 按同版源灯索引查询；未选灯和不属于该camera-mask的族没有Shadow读。
struct LocalShadowLookup {
    matrices:array<mat4x4<f32>,48>,
    positions:array<vec4<f32>,8>,
    mappings:array<vec4<u32>,8>,
    counts:vec4<u32>,
}
@group(2) @binding(11) var local_shadow_depth: texture_depth_2d_array;
@group(2) @binding(12) var<uniform> local_shadow_lookup: LocalShadowLookup;
fn local_shadow_face(v:vec3<f32>)->u32 {
    let a=abs(v);
    if a.x>=a.y && a.x>=a.z {return select(1u,0u,v.x>=0.0);}
    if a.y>=a.z {return select(3u,2u,v.y>=0.0);}
    return select(5u,4u,v.z>=0.0);
}
fn local_shadow_visibility(light_index:u32,world:vec3<f32>,normal:vec3<f32>)->f32 {
    let counts=local_shadow_lookup.counts;
    if counts.x>8u || counts.y>48u || counts.w!=0u {return 1.0;}
    for(var i=0u;i<counts.x;i+=1u) {
        let row=local_shadow_lookup.mappings[i];
        if row.x!=light_index {continue;}
        if (row.z!=1u && row.z!=6u) || row.w!=0u || row.y+row.z>counts.y {return 1.0;}
        var face=0u;
        if row.z==6u {face=local_shadow_face(world-local_shadow_lookup.positions[i].xyz);}
        let layer=row.y+face;
        let clip=local_shadow_lookup.matrices[layer]*vec4<f32>(world,1.0);
        if clip.w<=0.0 {return 1.0;}
        let ndc=clip.xyz/clip.w;
        let uv=ndc.xy*vec2<f32>(0.5,-0.5)+vec2<f32>(0.5);
        if any(uv<vec2<f32>(0.0)) || any(uv>vec2<f32>(1.0)) || ndc.z<0.0 || ndc.z>1.0 {return 1.0;}
        let direction=local_shadow_lookup.positions[i].xyz-world;
        let distance=length(direction);
        if distance<=0.0001 {return 1.0;}
        let bias=max(0.00015,0.001*(1.0-clamp(dot(normal,direction/distance),0.0,1.0)));
        // 局部影标准near0/far1，与主相机Reverse独立；沿原比较sampler。
        return textureSampleCompareLevel(local_shadow_depth,shadow_sampler,uv,i32(layer),ndc.z-bias);
    }
    return 1.0;
}
