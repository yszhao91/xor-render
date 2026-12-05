// CPU与Compute/FS共用64B灯行；完整整数掩码不借浮点params。
struct LocalLight {
    position_range: vec4<f32>,
    direction_cone: vec4<f32>,
    radiance_kind: vec4<f32>,
    // x照明、y投射，zw保留0；本批局部灯没有真实阴影消费者。
    layer_masks: vec4<u32>,
}
