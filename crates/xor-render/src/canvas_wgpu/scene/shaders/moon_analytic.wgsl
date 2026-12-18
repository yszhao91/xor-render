// 没有月面资产的普通场景沿用解析球面相位，不创建贴图或新管线。
fn moon_radiance(_tangent:vec3f,_moon:vec3f,face:vec3f,to_sun:vec3f,day:f32)->vec4f {
    return vec4f(vec3f(1.0,0.98,0.89)*(0.018*(1.0-day)+max(dot(face,to_sun),0.0)),1.0);
}

fn moon_gradients(_ray:vec3f) {}
