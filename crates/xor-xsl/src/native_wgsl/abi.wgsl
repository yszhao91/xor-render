// 纯函数ABI：宿主须从同版真实fragment输入构造，位置沿Renderer当前frame及空间单位。
struct XorSurfaceInput {
    uv0: vec2<f32>,
    uv1: vec2<f32>,
    uv0_dx: vec2<f32>,
    uv0_dy: vec2<f32>,
    uv1_dx: vec2<f32>,
    uv1_dy: vec2<f32>,
    world_position: vec3<f32>,
    world_position_dx: vec3<f32>,
    world_position_dy: vec3<f32>,
    normal_world: vec3<f32>,
    tangent_world: vec4<f32>,
    // 原Host提供的本帧时间，秒；不在语言编译器读取墙钟。
    time_seconds: f32,
    // 相机与world_position同属当前CanvasWorldFrame局部坐标，非稳定绝对世界坐标。
    camera_position: vec3<f32>,
    camera_forward: vec3<f32>,
    orthographic: bool,
    // 片元位置、视口原点及尺寸统一为物理pixel，原点在目标左上角。
    fragment_position: vec2<f32>,
    viewport_origin: vec2<f32>,
    viewport_size: vec2<f32>,
}
// 原始源texel的检查读取；越界或尚未驻留时value严格为零、valid为false。
struct XorTextureLoad {
    value: vec4<f32>,
    valid: bool,
}
