// 默认不声明新纹理/Uniform，不生成回退资源，不改变原灯颜色。
fn local_shadow_visibility(_light_index:u32,_world:vec3<f32>,_normal:vec3<f32>)->f32 {return 1.0;}
