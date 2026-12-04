// 实际 cosine-hemisphere pdf=NL/pi；有限求积，不能以采样点数宣称收敛。
fn sheen_cosine_sample(xi: vec2<f32>) -> vec3<f32> {
    let radius = sqrt(xi.y);
    let phi = 2.0 * PI * xi.x;
    return vec3<f32>(radius * cos(phi), radius * sin(phi), sqrt(1.0 - xi.y));
}
fn sheen_kernel_weight(view: vec3<f32>, light: vec3<f32>, roughness: f32) -> f32 {
    if view.z <= 0.0 || light.z <= 0.0 { return 0.0; }
    let half_vector = normalize(view + light);
    // BRDF*NL/pdf，因实际 pdf=NL/pi，不能多乘/漏乘一个NL。
    return PI * sheen_distribution(half_vector.z, roughness)
        * sheen_visibility(view.z, light.z, roughness);
}
