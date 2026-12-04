// 可信宿主局部接点微验证；IR redirect后必须证明该零桩不可达。
fn author_bridge(x:f32)->vec4<f32> { return vec4<f32>(0.0); }
@fragment fn fs(@builtin(position) position:vec4<f32>)->@location(0) vec4<f32> {
    return author_bridge(position.x*0.25);
}
// 仅GPU微验的可信全屏顶点入口。
@vertex fn vs(@builtin(vertex_index) index:u32)->@builtin(position) vec4<f32> {
    let p=array(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));
    return vec4<f32>(p[index],0.0,1.0);
}
