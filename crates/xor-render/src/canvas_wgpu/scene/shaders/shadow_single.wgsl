// 单图旧合同：布局、矩阵乘法次序、PCF与bias完整保留。
@group(2) @binding(0)
var directional_shadow: texture_depth_2d;
@group(2) @binding(1)
var shadow_sampler: sampler_comparison;

fn shadow_position(model: mat4x4<f32>, position: vec3<f32>) -> vec4<f32> {
    return scene.light_view_projection * model * vec4<f32>(position, 1.0);
}

fn shadow_visibility(world: vec3<f32>, normal: vec3<f32>, light: vec3<f32>) -> f32 {
    if scene.shadow_params.x < 0.5 {
        return 1.0;
    }
    let clip = scene.light_view_projection * vec4<f32>(world, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0 {
        return 1.0;
    }
    let dimensions = vec2<f32>(textureDimensions(directional_shadow));
    let texel = vec2<f32>(1.0) / dimensions;
    let bias = max(scene.shadow_params.y * (1.0 - dot(normal, light)), 0.00015);
    var visibility = 0.0;
    for (var y: i32 = -1; y <= 1; y += 1) {
        for (var x: i32 = -1; x <= 1; x += 1) {
            // 方向阴影只有mip0；显式层级采样不依赖Alpha剪裁后的隐式导数。
            visibility += textureSampleCompareLevel(
                directional_shadow,
                shadow_sampler,
                uv + vec2<f32>(f32(x), f32(y)) * texel,
                ndc.z - bias,
            );
        }
    }
    return visibility / 9.0;
}

