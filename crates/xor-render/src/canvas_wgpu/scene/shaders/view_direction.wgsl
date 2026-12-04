// Scene uniform ABI2：camera_position.w=1表示正交；XYZ仍为真实眼点。
fn view_direction(world: vec3<f32>) -> vec3<f32> {
    if scene.camera_position.w > 0.5 {
        // 相机Reverse-Z正交第三行是朝眼方向乘正深度比例；不得复用旧标准域的负号。
        return unit_direction(vec3<f32>(scene.view_projection[0].z,
            scene.view_projection[1].z, scene.view_projection[2].z));
    }
    return unit_direction(scene.camera_position.xyz - world);
}
