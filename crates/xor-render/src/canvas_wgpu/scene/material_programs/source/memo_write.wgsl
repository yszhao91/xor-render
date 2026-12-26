// 候选表面的法线、粗糙度与已过滤基色均保留 f32。天空与降水共查一次遮蔽树。
// 只把不等于合同默认值的标量写入三个空闲通道，第四个非默认值触发原材质路径。
let draw_id=input.interaction_lighting.x>>3u;
if draw_id<16777216u && material.transmission.w<=0.5 && material.flags.w != -2.0
    && material.flags.x<=0.5 && memo_compatible {
    let memo_base=weather_albedo(memo_reflectance,deposition);
    let thin=select(0.0,sampled.a,material.coverage.w==1u);
    let bits=select(0u,1u,memo_metal!=0.0) | select(0u,2u,memo_ao!=1.0)
        | select(0u,4u,thin!=0.0) | select(0u,8u,weather_wetness!=0.0)
        | select(0u,16u,ground_exposure!=1.0) | select(0u,32u,weather_sky_visibility!=1.0);
    if countOneBits(bits)<=3u {
        var extra=vec3<f32>(0.0);
        if (bits&32u)!=0u {extra.x=weather_sky_visibility;}
        if (bits&16u)!=0u {extra=vec3<f32>(ground_exposure,extra.xy);}
        if (bits&8u)!=0u {extra=vec3<f32>(weather_wetness,extra.xy);}
        if (bits&4u)!=0u {extra=vec3<f32>(thin,extra.xy);}
        if (bits&2u)!=0u {extra=vec3<f32>(memo_ao,extra.xy);}
        if (bits&1u)!=0u {extra=vec3<f32>(memo_metal,extra.xy);}
        // 24 位绘制号、6 位标志、朝向。偏置后绝对值位型落在 0x00800000..0x407fffff。
        let key=(0x00800000u+(draw_id<<6u)+bits) | select(0x80000000u,0u,front);
        result.albedo_metal=vec4<f32>(memo_base,extra.x);
        result.direction_rough=vec4<f32>(normal,roughness);
        result.memo_key=vec4<f32>(extra.y,input.position.z,bitcast<f32>(key),extra.z);
    }
}
