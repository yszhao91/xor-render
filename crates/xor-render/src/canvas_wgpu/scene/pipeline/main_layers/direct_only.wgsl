    // 不透明材质已通过有效行、透射、覆盖与法线检查。仅在额外项严格为零时省略它们。
    // 视口和材质均可逐帧改变；不把本帧天气、灯光、曝光或状态写入 PSO 缓存键。
    let direct_only = environment.intensity_max_lod_mode.z == 1.0 &&
        all(scene.light_counts.xy == vec2<u32>(0u)) && scene.shadow_params.x < 0.5 &&
        scene.sky_moon.w == 0.0 && all(scene.weather_surface == vec4<f32>(0.0)) &&
        all(scene.weather_light.xyz == vec3<f32>(0.0)) &&
        (scene.fog_density_height.x <= 0.0 || scene.fog_color_opacity.w <= 0.0) &&
        debug_view_mode() == 0u;
    if direct_only && material.flags.x <= 0.5 && material.flags.w == -1.0 &&
        material.coverage.w != 1u && material_reads() == 0u {
        var direct_result = material.emissive.rgb * material.emissive.w;
        if (input.interaction_lighting.y & scene.directional_direction.mask) != 0u &&
            any(scene.directional_radiance.xyz > vec3<f32>(0.0)) {
            let light_direction = normalize(-scene.directional_direction.xyz);
            let to_eye = view_direction(input.world_position);
            if dot(normal, light_direction) > 0.0 && dot(normal, to_eye) > 0.0 {
                let albedo = material_reflectance(input.color.rgb, material.base_color.rgb, sampled.rgb);
                let dry = filtered_specular_roughness(clamp(material.pbr.y, 0.04, 1.0), geometric_variance);
                direct_result += evaluate_light(albedo, normal, to_eye, light_direction,
                    scene.directional_radiance.xyz, clamp(material.pbr.x, 0.0, 1.0), dry, material_specular(material));
            }
        }
        return vec4<f32>(encode_hdr(direct_result), 1.0);
    }
