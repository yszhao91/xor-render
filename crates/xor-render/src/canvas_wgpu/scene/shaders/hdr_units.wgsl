// 内部16F存储单位；不是物理相机/自动曝光。所有HDR写入与后处理共享本定义。
const HDR_STORAGE_SCALE: f32 = 0.015625; // 1/64，保留低roughness的f32峰值。
const HDR_STORAGE_MAX: f32 = 65504.0;

// 仅用于已在f32定义域内计算的有限颜色；不能恢复之前的溢出/NaN。
fn clamp_hdr_storage(value: vec3<f32>) -> vec3<f32> {
    return clamp(value, vec3<f32>(0.0), vec3<f32>(HDR_STORAGE_MAX));
}

fn encode_hdr(value: vec3<f32>) -> vec3<f32> {
    return clamp_hdr_storage(value * HDR_STORAGE_SCALE);
}
