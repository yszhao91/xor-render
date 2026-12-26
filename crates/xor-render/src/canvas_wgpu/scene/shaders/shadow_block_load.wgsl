// 精简资源布局没有钳位采样器，直接读出相同的四行。
fn cascade_load_row(cascade:i32,x:vec4<i32>,y:i32)->vec4<f32> {
    return vec4<f32>(
        textureLoad(directional_shadow,vec2<i32>(x.x,y),cascade,0),
        textureLoad(directional_shadow,vec2<i32>(x.y,y),cascade,0),
        textureLoad(directional_shadow,vec2<i32>(x.z,y),cascade,0),
        textureLoad(directional_shadow,vec2<i32>(x.w,y),cascade,0));
}
fn cascade_block(layer:i32,at:vec2<i32>,size:f32,x:vec4<i32>,y:vec4<i32>)->ShadowFootprint {
    return ShadowFootprint(cascade_load_row(layer,x,y.x),cascade_load_row(layer,x,y.y),
        cascade_load_row(layer,x,y.z),cascade_load_row(layer,x,y.w));
}
