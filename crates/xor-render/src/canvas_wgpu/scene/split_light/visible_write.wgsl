    // 保留光学扩展、自发光、工具以及局部灯的原组合逻辑。负薄片值只标记该回退。
    if !optics.enabled && all(emissive==vec3<f32>(0.0)) &&
       (input.interaction_lighting.x&4u)==0u && scene.light_counts.x==0u && scene.light_counts.y==0u {
        var shadow_weight=0.0;
        // XOR_DIRECT_WEIGHT
        result.fixed_light=vec4<f32>(input.world_position,hit_depth);
        result.ambient_light=vec4<f32>(normal,roughness);
        result.surface_color=vec4<f32>(base,metallic);
        result.surface_response=vec4<f32>(shadow_weight,occlusion,weather_wetness,thin_direct_share);
        return result;
    }
