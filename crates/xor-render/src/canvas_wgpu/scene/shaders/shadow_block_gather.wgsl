// 取样中心在四个纹素的交点。环境布局的非比较采样器在两轴均 ClampToEdge，
// 边界外仍复制最近深度。Gather 的四个分量按左下、右下、右上、左上排列。
// 每个接收点的深度仍然独立，不能用单阈值的 GatherCompare 代替。
fn cascade_block(layer:i32,at:vec2<i32>,size:f32,x:vec4<i32>,y:vec4<i32>)->ShadowFootprint {
    let q = vec2<f32>(at);
    let a = textureGather(directional_shadow,environment_sampler,q/size,layer);
    let b = textureGather(directional_shadow,environment_sampler,(q+vec2<f32>(2.0,0.0))/size,layer);
    let c = textureGather(directional_shadow,environment_sampler,(q+vec2<f32>(0.0,2.0))/size,layer);
    let d = textureGather(directional_shadow,environment_sampler,(q+vec2<f32>(2.0))/size,layer);
    return ShadowFootprint(vec4<f32>(a.wz,b.wz),vec4<f32>(a.xy,b.xy),
        vec4<f32>(c.wz,d.wz),vec4<f32>(c.xy,d.xy));
}
