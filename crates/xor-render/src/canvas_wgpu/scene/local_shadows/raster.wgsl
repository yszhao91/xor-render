// 私有Raster只读80B行，不绑定正在写入的深度array。
struct LocalShadowRaster { matrix:mat4x4<f32>, masks:vec4<u32>, }
@group(2) @binding(7) var<uniform> local_shadow_raster:LocalShadowRaster;
fn shadow_position(model:mat4x4<f32>,position:vec3<f32>)->vec4<f32> {
    return local_shadow_raster.matrix*model*vec4<f32>(position,1.0);
}
// 同module未使用的主图entry仍须有效；local raster不消费此FS函数。
fn shadow_visibility(_world:vec3<f32>,_normal:vec3<f32>,_light:vec3<f32>)->f32 {return 1.0;}
