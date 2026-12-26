// 仅主图消费光学层、AO、自发光和灯光。梯度来自覆盖阶段。
    // 线性 ORM 同图同足迹只读一次。独立遮蔽、尚未驻留的图和自发光仍按原槽取样。
    var sampled_occlusion = 1.0;
    if (reads & 4u) != 0u {
        sampled_occlusion = sampled_pbr.r;
    } else if (reads & 2u) != 0u {
        sampled_occlusion = textureSampleGrad(occlusion_texture, occlusion_sampler, slot_uv(input.uv, 3u),
            slot_gradient(uv_dx, 3u) * material_sampling.scale_23.zw, slot_gradient(uv_dy, 3u) * material_sampling.scale_23.zw).r;
    }
    var sampled_emissive = vec3<f32>(1.0);
    if (reads & 8u) != 0u {
        sampled_emissive = textureSampleGrad(emissive_texture, emissive_sampler, slot_uv(input.uv, 4u),
            slot_gradient(uv_dx, 4u) * emissive_scale, slot_gradient(uv_dy, 4u) * emissive_scale).rgb;
    }
    let optics=material_specular(material);
    let view = view_direction(input.world_position);
    let metallic = clamp(material.pbr.x * sampled_pbr.b, 0.0, 1.0);
    let occlusion = mix(1.0, sampled_occlusion, material.pbr.z);
    let emissive = material.emissive.rgb * material.emissive.w * sampled_emissive;
    // glTF为非预乘alpha；Opaque/Mask保持原1，Blend由线性HDR over PSO消费。
    let alpha = select(1.0, clamp(coverage, 0.0, 1.0), material.flags.w == -2.0);
    // 工具身份来自原实例/Meta同版bit2，不把所有Unlit对象当作编辑工具。
    if debug_view_mode() != 0u && (input.interaction_lighting.x & 4u) == 0u {
        return vec4<f32>(encode_hdr(debug_surface_color(input, material, sampled,
            normal, sampled_pbr, occlusion)), alpha);
    }
    if material.flags.x > 0.5 {
        let base = input.color.rgb * material.base_color.rgb * sampled.rgb;
        return vec4<f32>(
            encode_hdr(debug_tool_color(base + emissive)),
            alpha
        );
    }
    let authored_base = material_reflectance(input.color.rgb, material.base_color.rgb, sampled.rgb);
    let base = weather_albedo(authored_base,deposition);
    var lit = indirect_environment(base, normal, view, metallic, roughness, occlusion, optics);
    // 天空放电作为瞬态半球漫射照明；Unlit、发光与金属反射不接受此项。
    if scene.weather_light.x>0.0 {
        lit += physical_reflectance(base)*lightning_radiance()*weather_sky_visibility
            *(0.35+0.65*max(normal.y,0.0))*(1.0-metallic)*occlusion;
    }
    lit += emissive;
    // 仅直接照明筛层；环境、发光与上面的unlit路径保持作者语义。
    if (input.interaction_lighting.y & scene.directional_direction.mask) != 0u
        && any(scene.directional_radiance.xyz > vec3<f32>(0.0)) {
        let directional = normalize(-scene.directional_direction.xyz);
        // 阴影比较对应真实接收三角形；贴图法线只参与BRDF，不能改变接收平面。
        let receiver_normal = shadow_receiver_normal(world_dx, world_dy, input.normal, normal, front);
        thin_direct_share=select(0.0,clamp(sampled.a,0.0,1.0),material.coverage.w==1u);
        // 基底 BRDF 与薄片透光的支撑域。附加光学层可能有独立法线，仍走完整路径。
        let nl = dot(normal, directional);
        let accepts_sun = dot(normal, view)>0.0 && (nl>0.0 || (thin_direct_share>0.0 && nl<0.0));
        if INDEPENDENT_LIGHT_LOBES || accepts_sun {
            let incident_normal=thin_shadow_normal(receiver_normal,directional,thin_direct_share);
            // 完全遮蔽时太阳项严格为零，半影仍按原完整体采样与光学模型计算。
            let receiver_visibility = shadow_visibility(input.world_position, incident_normal, directional);
            if receiver_visibility!=0.0 {
                let shadow = receiver_visibility * cloud_shadow_visibility(input.world_position, directional);
                lit += evaluate_light(base, normal, view, directional,
                    scene.directional_radiance.xyz, metallic, roughness,optics) * shadow;
            }
        }
        thin_direct_share=0.0;
    }

    lit = local_lighting(lit, input, base, normal, view, metallic, roughness,optics);
    return vec4<f32>(encode_hdr(lit), alpha);
}
