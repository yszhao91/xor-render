    let input = SceneOutput(vertex.position, vertex.world_position, vertex.normal,
        vertex.uv, vertex.color, vertex.tangent, vertex.material_slot,
        vertex.bitangent, vertex.interaction_lighting);
    // 与主图一致：所有quad导数先于材质有效性和Mask discard计算。
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    let world_dx = dpdx(input.world_position);
    let world_dy = dpdy(input.world_position);
    let geometric_variance = geometric_specular_variance(input.normal);
    let material = load_material(input);
    let sampled = textureSampleGrad(base_color_texture, material_sampler,
        slot_uv(input.uv, 0u), slot_gradient(uv_dx, 0u) * material_sampling.scale_01.xy,
        slot_gradient(uv_dy, 0u) * material_sampling.scale_01.xy);
    let sampled_pbr = textureSampleGrad(metallic_roughness_texture,
        metallic_roughness_sampler, slot_uv(input.uv, 2u),
        slot_gradient(uv_dx, 2u) * material_sampling.scale_23.xy,
        slot_gradient(uv_dy, 2u) * material_sampling.scale_23.xy);
    let normal_surface = surface_normal_and_frame(input, material, front, slot_gradient(uv_dx, 1u),
        slot_gradient(uv_dy, 1u), world_dx, world_dy);
    var normal = normal_surface.normal;
    let texture_variance = surface_texture_normal_variance(input, material, normal_surface,
        slot_gradient(uv_dx, 1u), slot_gradient(uv_dy, 1u));
    // 导数与纹理法线方差已就绪。先裁剪覆盖，再对存活片元计算遮蔽、雨雪和水膜。
    let coverage = material_mask_opacity(material, sampled, input.color.a);
    apply_alpha_mask(material, coverage);
    let deposition = weather_deposition(input.world_position,normal,input.normal,material.flags.x,material.flags.w,input.interaction_lighting.x,false);
    normal = weather_ripple(input.world_position,normal,deposition,world_dx,world_dy);
    let roughness = filtered_specular_roughness(
        weather_roughness(clamp(material.pbr.y * sampled_pbr.g, 0.04, 1.0),deposition), geometric_variance + texture_variance);
