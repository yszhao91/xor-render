// 唯一400B票据行供FS与VS共同借用；私有Raster不采样正在写的数组。
struct ShadowCsmParams {
    light_view_projections: array<mat4x4<f32>, 4>,
    split_far: vec4<f32>,
    blend_start: vec4<f32>,
    bias_texel: array<vec4<f32>, 4>,
    camera_forward: vec4<f32>,
    fade: vec4<f32>,
    counts: vec4<u32>,
}
struct ShadowSliceSelector { counts: vec4<u32>, }
@group(2) @binding(0) var directional_shadow: texture_depth_2d_array;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;
@group(2) @binding(7) var<uniform> shadow_csm: ShadowCsmParams;
@group(2) @binding(8) var<uniform> shadow_selector: ShadowSliceSelector;

fn shadow_position(model: mat4x4<f32>, position: vec3<f32>) -> vec4<f32> {
    // selector由同获准目录产生；不重算矩阵或用Scene单图矩阵替代。
    let cascade = min(shadow_selector.counts.x, shadow_csm.counts.x - 1u);
    return shadow_csm.light_view_projections[cascade] * model * vec4<f32>(position, 1.0);
}
