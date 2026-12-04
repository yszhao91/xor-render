// Legacy无HDR bank仅支持aniso；作者Sheen在pure family门明确拒绝，非静默缺层。
fn sheen_ready_weight()->f32{return 0.0;}
fn sheen_base_scale(nv:f32)->f32{return 1.0;}
fn sheen_direct(under:vec3<f32>,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,radiance:vec3<f32>)->vec3<f32>{return under;}
fn sheen_indirect(under:vec3<f32>,n:vec3<f32>,v:vec3<f32>,occlusion:f32)->vec3<f32>{return under;}
