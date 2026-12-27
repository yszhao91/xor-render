    let optics=SpecularSurface();
    weather_receiver=hit.xyz;
    var metallic=color.w;
    var occlusion=response.y*ao;
    var visibility=response.x;
    var thin=response.w;
    // XOR_LATE_READ
    if response.w>=2.0 {
        // 标记只包含二元常量。AO 仍乘本像素精确的屏幕遮蔽，湿度保留 f32。
        let code=u32(response.w)-2u;
        metallic=f32((code>>1u)&1u);
        thin=f32(code&1u);
        occlusion=ao;
        weather_wetness=color.w;
        if code<4u {
            visibility=shadow_visibility(hit.xyz,response.xyz,normalize(-scene.directional_direction.xyz));
        } else {
            ground_exposure=response.y;
            weather_sky_visibility=response.z;
        }
    } else {
        weather_wetness=response.z;
        let deposited=any(vec3<f32>(scene.weather_surface.zw,scene.weather_light.z)!=vec3<f32>(0.0));
        let shelter=weather_shelter_exposure(hit.xyz,select(2u,3u,deposited));
        weather_sky_visibility=shelter.y;
        ground_exposure=shelter.x;
    }
