// 主图/seed使用同一module、相同两次矩阵乘法和invariant位置输出。
// 这只闭合跨入口位置表达式，不把原生Raster的XY/depth误差界假作已经证明。
struct ScenePosition { world: vec4<f32>, clip: vec4<f32> }
fn scene_position(model: mat4x4<f32>, local: vec3<f32>, view_projection: mat4x4<f32>) -> ScenePosition {
    let world = model * vec4<f32>(local, 1.0);
    return ScenePosition(world, view_projection * world);
}
