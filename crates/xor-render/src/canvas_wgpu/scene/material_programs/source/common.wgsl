// 默认构造全零connected；非有限的单个连接精确回原effective值。
struct AuthorSample {value:vec4<f32>,valid:bool,}
fn ag_finite(x:f32)->bool{return abs(x)<=bitcast<f32>(0x7f7fffffu);}
fn ag_finite2(x:vec2<f32>)->bool{return all(abs(x)<=vec2<f32>(bitcast<f32>(0x7f7fffffu)));}
fn ag_finite3(x:vec3<f32>)->bool{return all(abs(x)<=vec3<f32>(bitcast<f32>(0x7f7fffffu)));}
fn ag_roughness(original:f32,a:AuthorSurface)->f32 {
    if (a.connected&4u)!=0u {return clamp(a.roughness,0.04,1.0);}return original;
}
