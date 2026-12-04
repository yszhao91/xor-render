// Preview/Disabled没有物理HDR顶层环境积分，仍按视角透过率衰减原base ambient。
fn clearcoat_environment_without_f(normal:vec3<f32>,view:vec3<f32>,roughness:f32)->vec3<f32>{return vec3<f32>(0.0);}
