// 只在Control变体声明slot52；线性单mip，无sampler，域借原地形UV与144B变换。
@group(1) @binding(52) var terrain_control:texture_2d<f32>;
fn ag_terrain_control(uv:vec2<f32>)->vec4<f32> {
    let dimensions=textureDimensions(terrain_control);
    let point=clamp(uv,vec2<f32>(0.0),vec2<f32>(1.0))*vec2<f32>(dimensions-vec2<u32>(1u));
    let lo=vec2<i32>(floor(point));let hi=min(lo+vec2<i32>(1),vec2<i32>(dimensions)-vec2<i32>(1));
    let f=fract(point);
    let a=textureLoad(terrain_control,lo,0);
    let b=textureLoad(terrain_control,vec2<i32>(hi.x,lo.y),0);
    let c=textureLoad(terrain_control,vec2<i32>(lo.x,hi.y),0);
    let d=textureLoad(terrain_control,hi,0);
    return mix(mix(a,b,f.x),mix(c,d,f.x),f.y);
}
fn ag_control_weights(automatic:vec3<f32>,control:vec4<f32>)->vec3<f32> {
    return automatic*(1.0-control.a)+control.rgb;
}
