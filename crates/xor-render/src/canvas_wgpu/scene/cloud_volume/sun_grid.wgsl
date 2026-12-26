// 光线在云底相交时，云底以下所有未截断的接收点共享相同的光段。
// 每个格点间隔 0.25 m，世界格对齐。相机平移只替换露出的格点，不带动纹理。
fn sun_grid_origin(light:vec3<f32>)->vec2<f32> {
    let eye=scene.camera_position.xyz;
    let base=eye.xz+light.xz*((scene.cloud_layer.x-eye.y)/light.y);
    return floor(base*4.0)-128.0;
}
fn sun_grid_offset()->vec2<i32> {
    return vec2<i32>(i32(ceil(scene.viewport_rect.z*0.5)),0);
}
