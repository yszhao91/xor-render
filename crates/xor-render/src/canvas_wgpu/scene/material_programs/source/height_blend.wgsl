// 材质ARM.a是微高度，不是世界海拔；原零权重层不参与竞争。
fn ag_terrain_height_weights(base:vec3<f32>,height:vec3<f32>,strength:f32,transition:f32)->vec3<f32> {
    let positive=max(base,vec3<f32>(0.0));
    let sum=dot(positive,vec3<f32>(1.0));
    if sum<=0.0 {return vec3<f32>(1.0,0.0,0.0);}
    let weights=positive/sum;
    if strength<=0.0 {return weights;}
    let splat=clamp(height,vec3<f32>(0.0),vec3<f32>(1.0))*weights*strength;
    let maximum=max(splat.x,max(splat.y,splat.z));
    let combined=(max(splat+vec3<f32>(transition-maximum),vec3<f32>(0.0))+vec3<f32>(0.000001))*weights;
    let total=dot(combined,vec3<f32>(1.0));
    if total<=0.0 {return weights;}
    return combined/total;
}
