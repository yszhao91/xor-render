// 16B真实混合类型：整数mask独立于三分量浮点向量，不作浮点转换。
struct DirectionalVector { xyz: vec3<f32>, mask: u32, }

struct SceneParams {
    view_projection: mat4x4<f32>,
    light_view_projection: mat4x4<f32>,
    camera_position: vec4<f32>,
    directional_direction: DirectionalVector,
    directional_radiance: DirectionalVector,
    local_positions_range: array<vec4<f32>, 4>,
    local_directions_cone: array<vec4<f32>, 4>,
    local_radiance_kind: array<vec4<f32>, 4>,
    light_counts: vec4<u32>,
    shadow_params: vec4<f32>,
    cluster_grid: vec4<u32>,
    viewport_origin: vec4<f32>,
    depth_forward: vec4<f32>,
    depth_slice: vec4<f32>,
    depth_grid: vec4<u32>,
    canvas_clear_color: vec4<f32>,
    local_illumination_masks: vec4<u32>,
    // ABI9：同视图裁剪投影与旋转，移除相机平移避免大坐标差分。
    ray_reconstruction_matrix: mat4x4<f32>,
    fog_color_opacity:vec4<f32>,
    fog_density_height:vec4<f32>,
    fog_distance:vec2<f32>,
    // ABI15复用原雾距离块的保留位。未穿越云层的太阳照度，以10000 lx为一单位。
    sky_solar_illuminance:f32,
    atmosphere_padding:f32,
    viewport_rect: vec4<f32>,
    // ABI13：x为唯一Host模拟秒，yzw为相机从眼点朝场景的单位前向。
    shader_frame: vec4<f32>,
    // ABI14，太阳/月亮xyz均从观察者指向天体。月亮w为云步数，0关闭整组大气。
    sky_sun: vec4<f32>,
    sky_moon: vec4<f32>,
    cloud_layer: vec4<f32>,
    cloud_wind: vec4<f32>,
    weather_surface: vec4<f32>,
    weather_light: vec4<f32>,
    celestial: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> scene: SceneParams;
