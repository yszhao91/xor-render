// 同一VS/覆盖用于主HDR及TAA响应；加法首域不声称Alpha排序。
struct Particle { position_age:vec4<f32>, velocity_life:vec4<f32>, color:vec4<f32>, shape:vec4<f32> }
struct View { projection:mat4x4<f32>, inverse:mat4x4<f32>, model:mat4x4<f32>, right:vec4<f32>, up:vec4<f32>, forward:vec4<f32>, rect:vec4<f32>, camera_position:vec4<f32>, fog_color_opacity:vec4<f32>, fog_density_height:vec4<f32>, fog_distance:vec4<f32> }
@group(0) @binding(0) var<storage,read> particles:array<Particle>;
@group(0) @binding(1) var<storage,read> live:array<u32>;
@group(0) @binding(2) var<uniform> view:View;
@group(0) @binding(3) var scene_depth:texture_2d<f32>;
struct Output { @builtin(position) clip:vec4<f32>, @location(0) uv:vec2<f32>, @location(1) world:vec3<f32>, @location(2) color:vec4<f32> }
@vertex fn vs_particle(@builtin(vertex_index) vertex:u32,@builtin(instance_index) instance:u32)->Output {
    let p=particles[live[instance]];
    var corner=vec2<f32>(-1.0,-1.0);
    switch vertex { case 1u,4u:{corner=vec2<f32>(1.0,-1.0);} case 2u,3u:{corner=vec2<f32>(-1.0,1.0);} case 5u:{corner=vec2<f32>(1.0,1.0);} default:{} }
    let center=(view.model*vec4<f32>(p.position_age.xyz,1.0)).xyz;
    let world=center+(view.right.xyz*corner.x+view.up.xyz*corner.y)*p.shape.x*0.5;
    var out:Output; out.clip=view.projection*vec4<f32>(world,1.0); out.uv=corner; out.world=world;
    out.color=vec4<f32>(p.color.rgb,p.color.a*max(0.0,1.0-p.position_age.w/p.velocity_life.w)); return out;
}
fn coverage(input:Output)->f32 {
    let radius=dot(input.uv,input.uv);
    if(radius>=1.0) { discard; }
    var fade=1.0-radius;
    if(view.right.w>0.0) {
        let pixel=vec2<i32>(input.clip.xy);
        let depth=textureLoad(scene_depth,pixel,0).x;
        if(depth>0.0) {
            let local=(input.clip.xy-view.rect.xy)/view.rect.zw;
            let point=view.inverse*vec4<f32>(local.x*2.0-1.0,1.0-local.y*2.0,depth,1.0);
            let gap=dot(point.xyz/point.w-input.world,view.forward.xyz);
            fade*=clamp(gap/view.right.w,0.0,1.0);
        }
    }
    let alpha=input.color.a*fade;
    if(alpha<=0.0) { discard; }
    return alpha;
}
@fragment fn fs_particle(input:Output)->@location(0) vec4<f32> {
    let alpha=coverage(input);
    var direction=view.forward.xyz;
    if view.camera_position.w<0.5 {let delta=input.world-view.camera_position.xyz;let scale=max(max(abs(delta.x),abs(delta.y)),abs(delta.z));if scale>0.0 {direction=normalize(delta/scale);}}
    let fog=fog_query(input.world,view.camera_position,direction,view.fog_color_opacity,view.fog_density_height,view.fog_distance);
    return vec4<f32>(input.color.rgb*alpha*fog.transmittance/64.0,0.0);
}
@fragment fn fs_particle_reactive(input:Output)->@location(0) f32 {
    let alpha=coverage(input); return select(0.0,1.0,alpha>0.0);
}
