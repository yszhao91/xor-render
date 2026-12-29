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
// 对Y向上的实例，把世界风投影回旋转、缩放后的局部XZ。仅归一方向，振幅仍以模型局部米计。
fn wind_axis(model:mat4x4<f32>,velocity:vec2<f32>,weather:u32)->vec3<f32> {
    if weather==0u {return wind.direction_amplitude.xyz;}
    let x=model[0].xyz;let z=model[2].xyz;
    let d=vec2<f32>(dot(x.xz,velocity),dot(z.xz,velocity))/max(vec2<f32>(dot(x,x),dot(z,z)),vec2<f32>(1e-20));
    let inv=inverseSqrt(max(dot(d,d),1e-20));
    return vec3<f32>(d.x,0.0,d.y)*inv;
}
// 仅深度、投影与历史位置需要这个入口。根部、静风和零相位先返回，省去局部轴变换。
const WIND_LATE_AXIS=false;
fn wind_position_at(position:vec3<f32>,phase_sin:f32,model:mat4x4<f32>,velocity:vec2<f32>,weather:u32)->vec3<f32> {
    var direction:vec3<f32>;
    if !WIND_LATE_AXIS {direction=wind_axis(model,velocity,weather);}
    if wind.state.x==0u || wind.direction_amplitude.w==0.0 || phase_sin==0.0
        || position.y<=wind.bend.x {return position;}
    if WIND_LATE_AXIS {direction=wind_axis(model,velocity,weather);}
    let displacement=wind.direction_amplitude.w*phase_sin*wind_weight(position.y).x;
    return position+direction*displacement;
}
fn wind_current_position(position:vec3<f32>,model:mat4x4<f32>)->vec3<f32>{
    return wind_position_at(position,wind.bend.z,model,wind.reserved.xy,wind.state.z);
}
fn wind_previous_position(position:vec3<f32>,model:mat4x4<f32>)->vec3<f32>{
    return wind_position_at(position,wind.bend.w,model,wind.reserved.zw,wind.state.w);
}
// 归一只去正比例，先缩最大分量；有限大斜率与作者大N/T不制造Inf。
fn wind_unit(v:vec3<f32>)->vec3<f32>{
    let m=max(max(abs(v.x),abs(v.y)),abs(v.z));
    if m==0.0{return v;}
    return normalize(v/m);
}
fn wind_current_frame(position:vec3<f32>,normal:vec3<f32>,tangent:vec4<f32>,model:mat4x4<f32>)->WindVertex {
    if wind.state.x==0u || wind.direction_amplitude.w==0.0 || wind.bend.z==0.0 { return WindVertex(position,normal,tangent); }
    // 根高以下位移与导数恒为零，原始法线、切线保持和无风帧相同，避免阵风切换时跳变。
    if position.y<=wind.bend.x {return WindVertex(position,normal,tangent);}
    let weights=wind_weight(position.y);
    let c=wind.direction_amplitude.w*wind.bend.z;
    // 先算c/H：冷门证明该比值可表示，不先生成可能溢出的1/H。
    let gradient=(c/wind.bend.y)*weights.y;
    let direction=wind_axis(model,wind.reserved.xy,wind.state.z);
    // J=I+d⊗e_y*g，det1；逆转置作用N，J作用T，原镜像手性保持。
    let n0=wind_unit(normal);let t0=wind_unit(tangent.xyz);
    let n=wind_unit(n0-vec3<f32>(0.0,dot(direction,n0)*gradient,0.0));
    let t=wind_unit(t0+direction*(t0.y*gradient));
    return WindVertex(position+direction*(c*weights.x),n,vec4<f32>(t,tangent.w));
}
