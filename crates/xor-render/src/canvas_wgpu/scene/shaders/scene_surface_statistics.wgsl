// 共享表面着色、方向阴影采样与局部光计算；BRDF单独定义。
@fragment
fn fs_scene(input: SceneOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // 包含无效材质槽discard的所有分支之前，统一quad内生成全部导数。
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    let world_dx = dpdx(input.world_position);
    let world_dy = dpdy(input.world_position);
    let geometric_variance = geometric_specular_variance(input.normal);
    let material = load_material(input);
    let sampled = textureSampleGrad(base_color_texture, material_sampler, slot_uv(input.uv, 0u),
        slot_gradient(uv_dx, 0u) * material_sampling.scale_01.xy, slot_gradient(uv_dy, 0u) * material_sampling.scale_01.xy);
    let sampled_pbr = textureSampleGrad(metallic_roughness_texture, metallic_roughness_sampler, slot_uv(input.uv, 2u),
        slot_gradient(uv_dx, 2u) * material_sampling.scale_23.xy, slot_gradient(uv_dy, 2u) * material_sampling.scale_23.xy);
    let sampled_occlusion = textureSampleGrad(occlusion_texture, occlusion_sampler, slot_uv(input.uv, 3u),
        slot_gradient(uv_dx, 3u) * material_sampling.scale_23.zw, slot_gradient(uv_dy, 3u) * material_sampling.scale_23.zw).r;
    let sampled_emissive = textureSampleGrad(emissive_texture, emissive_sampler, slot_uv(input.uv, 4u),
        slot_gradient(uv_dx, 4u) * material_sampling.emissive_scale, slot_gradient(uv_dy, 4u) * material_sampling.emissive_scale).rgb;
    let normal_surface = surface_normal_and_frame(input, material, front, slot_gradient(uv_dx, 1u), slot_gradient(uv_dy, 1u), world_dx, world_dy);
    let optics=material_specular(material);
    var normal = normal_surface.normal;
    let texture_variance = surface_texture_normal_variance(input, material, normal_surface,
        slot_gradient(uv_dx, 1u), slot_gradient(uv_dy, 1u));
    let view = view_direction(input.world_position);
    let metallic = clamp(material.pbr.x * sampled_pbr.b, 0.0, 1.0);
    // 导数与纹理法线方差已就绪。先裁剪覆盖，再对存活片元计算遮蔽、雨雪和水膜。
    // 只推迟真正潜在透射行；混合Storage中的factor0/全金属行仍进入opaque背景。
    if material.transmission.w>0.5 {discard;}
    let coverage = material_mask_opacity(material, sampled, input.color.a);
    apply_alpha_mask(material, coverage);
    let deposition = weather_deposition(input.world_position,normal,input.normal,material.flags.x,material.flags.w,input.interaction_lighting.x,true);
    normal = weather_ripple(input.world_position,normal,deposition,world_dx,world_dy);
    let roughness = filtered_specular_roughness(
        weather_roughness(clamp(material.pbr.y * sampled_pbr.g, 0.04, 1.0),deposition), geometric_variance + texture_variance);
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
    if (input.interaction_lighting.y & scene.directional_direction.mask) != 0u {
        let directional = normalize(-scene.directional_direction.xyz);
        let receiver_normal = shadow_receiver_normal(world_dx, world_dy, input.normal, normal, front);
        thin_direct_share=select(0.0,clamp(sampled.a,0.0,1.0),material.coverage.w==1u);
        let incident_normal=thin_shadow_normal(receiver_normal,directional,thin_direct_share);
        // 完全遮蔽时太阳项严格为零，半影仍按原完整体采样与光学模型计算。
        let receiver_visibility = shadow_visibility(input.world_position, incident_normal, directional);
        if receiver_visibility!=0.0 {
            let shadow = receiver_visibility * cloud_shadow_visibility(input.world_position, directional);
            lit += evaluate_light(base, normal, view, directional,
                scene.directional_radiance.xyz, metallic, roughness,optics) * shadow;
        }
        thin_direct_share=0.0;
    }

    lit = local_lighting(lit, input, base, normal, view, metallic, roughness,optics);
    return vec4<f32>(encode_hdr(lit), alpha);
}
