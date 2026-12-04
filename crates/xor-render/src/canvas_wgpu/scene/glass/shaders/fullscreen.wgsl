// 三角覆盖整个独立view背景；position.xy始终是局部像素。
@vertex fn vs_full(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
    let xy=array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(xy[i],0.0,1.0);
}
