    // 不改变原四附件或精度。能由标签精确恢复金属度、AO 和薄片权重时才复用空出的通道。
    if !optics.enabled && all(emissive==vec3<f32>(0.0)) &&
       (input.interaction_lighting.x&4u)==0u && scene.light_counts.x==0u && scene.light_counts.y==0u {
        result.fixed_light=vec4<f32>(input.world_position,hit_depth);
        result.ambient_light=vec4<f32>(normal,roughness);
        result.surface_color=vec4<f32>(base,metallic);
        let binary_material=occlusion==1.0 && (metallic==0.0 || metallic==1.0);
        var shadow_weight=0.0;
        // XOR_DIRECT_WEIGHT
        if binary_material && (thin_direct_share==0.0 || thin_direct_share==1.0) {
            // 6..9 保留原接收结果和两路天气暴露，着色时无需再次遍历遮蔽树。
            result.surface_color.w=weather_wetness;
            let tag=6.0+2.0*metallic+thin_direct_share;
            result.surface_response=vec4<f32>(shadow_weight,ground_exposure,weather_sky_visibility,tag);
        } else {
            result.surface_response=vec4<f32>(shadow_weight,occlusion,weather_wetness,thin_direct_share);
        }
        return result;
    }
