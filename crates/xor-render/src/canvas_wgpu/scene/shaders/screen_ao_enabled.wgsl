// 同实际主图像素读取原atlas；只有间接光调用，CAD区域由AO清为1。
@group(2) @binding(10) var screen_ao_texture: texture_2d<f32>;
fn screen_ao_visibility(pixel: vec2<f32>) -> f32 {
    return textureLoad(screen_ao_texture,vec2<i32>(pixel),0).x;
}
