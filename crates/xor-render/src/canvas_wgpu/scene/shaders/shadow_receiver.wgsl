// 阴影比较使用真实接收三角形；BRDF贴图/细法线不能改变接收平面和偏置。
// 退化投影保留旧着色法线回退，正反面朝向仍由原几何法线决定。
fn shadow_receiver_normal(world_dx: vec3<f32>, world_dy: vec3<f32>,
    geometry_normal: vec3<f32>, shading_fallback: vec3<f32>, front: bool) -> vec3<f32> {
    let plane = cross(world_dx, world_dy);
    let plane_length = length(plane);
    if plane_length > 0.00000001 {
        let receiver = plane / plane_length;
        return select(-receiver, receiver,
            dot(receiver, select(-geometry_normal, geometry_normal, front)) >= 0.0);
    }
    return shading_fallback;
}
