if response.w>=18.0 {
    let tag=u32(response.w);
    thin=f32(tag&1u);
    weather_wetness=response.z;
    ground_exposure=1.0;
    weather_sky_visibility=1.0;
    if tag>=20u {
        metallic=f32((tag>>1u)&1u);
        ground_exposure=select(1.0,color.w,tag>=24u);
        weather_sky_visibility=select(color.w,1.0,tag>=24u);
    }
} else
