// 点/聚光实际距离和角度消费；候选球体可以保守多选，不能漏光。
fn evaluate_local_light(world:vec3<f32>,base:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,
    metallic:f32,roughness:f32,position_range:vec4<f32>,direction_cone:vec4<f32>,radiance_kind:vec4<f32>,optics:SpecularSurface)->vec3<f32> {
    // 精确零贡献在距离/BRDF之前退出；保留原光序和所有非零能量，不做亮度阈值裁剪。
    if all(radiance_kind.rgb==vec3<f32>(0.0)){return vec3<f32>(0.0);}
    let to_light=position_range.xyz-world;
    let distance=max(length(to_light),0.0001);
    if distance>=position_range.w {return vec3<f32>(0.0);}
    let light=to_light/distance;
    let range_falloff=pow(clamp(1.0-distance/position_range.w,0.0,1.0),2.0);
    let distance_falloff=1.0/(1.0+distance*distance*0.15);
    var cone=1.0;
    if radiance_kind.w>1.5 {
        let alignment=dot(normalize(direction_cone.xyz),-light);
        cone=smoothstep(direction_cone.w,min(1.0,direction_cone.w+0.08),alignment);
    }
    if cone==0.0{return vec3<f32>(0.0);}
    return evaluate_light(base,normal,view,light,radiance_kind.rgb*range_falloff*distance_falloff*cone,metallic,roughness,optics);
}
