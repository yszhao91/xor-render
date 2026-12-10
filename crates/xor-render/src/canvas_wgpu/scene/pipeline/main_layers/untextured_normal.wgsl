// 无normal资源沿原几何N/双面合同；不改变镜像手性或顶点插值。
fn surface_normal(input: SceneOutput, material: MaterialParams, front: bool,
    uv_dx: vec2<f32>, uv_dy: vec2<f32>, world_dx: vec3<f32>, world_dy: vec3<f32>) -> vec3<f32> {
    var normal = input.normal;
    if material.flags.y > 0.5 && !front { normal = -normal; }
    return stable_normalize(normal, vec3<f32>(0.0, 1.0, 0.0));
}
