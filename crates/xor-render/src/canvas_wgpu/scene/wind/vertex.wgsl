// 同一静态G0配方同时服务相机/方向与局部影，不借相机方向定义风。
struct WindUniform {
    direction_amplitude:vec4<f32>, bend:vec4<f32>,
    state:vec4<u32>, reserved:vec4<f32>,
}
@group(0) @binding(7) var<uniform> wind:WindUniform;
struct WindVertex { position:vec3<f32>, normal:vec3<f32>, tangent:vec4<f32> }
fn wind_weight(y:f32)->vec2<f32> {
    let u=clamp((y-wind.bend.x)/wind.bend.y,0.0,1.0);
    let weight=u*u*(3.0-2.0*u);
    var derivative=0.0;
    if u>0.0 && u<1.0 { derivative=6.0*u*(1.0-u); }
    return vec2<f32>(weight,derivative);
}
fn wind_position_at(position:vec3<f32>,phase_sin:f32)->vec3<f32> {
    if wind.state.x==0u || wind.direction_amplitude.w==0.0 {return position;}
    let displacement=wind.direction_amplitude.w*phase_sin*wind_weight(position.y).x;
    return position+wind.direction_amplitude.xyz*displacement;
}
fn wind_current_position(position:vec3<f32>)->vec3<f32>{
    return wind_position_at(position,wind.bend.z);
}
fn wind_previous_position(position:vec3<f32>)->vec3<f32>{
    return wind_position_at(position,wind.bend.w);
}
// 归一只去正比例，先缩最大分量；有限大斜率与作者大N/T不制造Inf。
fn wind_unit(v:vec3<f32>)->vec3<f32>{
    let m=max(max(abs(v.x),abs(v.y)),abs(v.z));
    if m==0.0{return v;}
    return normalize(v/m);
}
fn wind_current_frame(position:vec3<f32>,normal:vec3<f32>,tangent:vec4<f32>)->WindVertex {
    if wind.state.x==0u || wind.direction_amplitude.w==0.0 { return WindVertex(position,normal,tangent); }
    let weights=wind_weight(position.y);
    let c=wind.direction_amplitude.w*wind.bend.z;
    // 先算c/H：冷门证明该比值可表示，不先生成可能溢出的1/H。
    let gradient=(c/wind.bend.y)*weights.y;
    let direction=wind.direction_amplitude.xyz;
    // J=I+d⊗e_y*g，det1；逆转置作用N，J作用T，原镜像手性保持。
    let n0=wind_unit(normal);let t0=wind_unit(tangent.xyz);
    let n=wind_unit(n0-vec3<f32>(0.0,dot(direction,n0)*gradient,0.0));
    let t=wind_unit(t0+direction*(t0.y*gradient));
    return WindVertex(position+direction*(c*weights.x),n,vec4<f32>(t,tangent.w));
}
