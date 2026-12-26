// 主图和表面按相同的几何导数、UV 和驻留尺度计算几何方差及覆盖输入。
    // 包含无效材质槽discard的所有分支之前，统一quad内生成全部导数。
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    let world_dx = dpdx(input.world_position);
    let world_dy = dpdy(input.world_position);
    let geometric_variance = geometric_specular_variance(input.normal);
    let material = load_material(input);
    // XOR_BASE_SAMPLE
    let sampled = textureSampleGrad(base_color_texture, material_sampler, slot_uv(input.uv, 0u),
        slot_gradient(uv_dx, 0u) * material_sampling.scale_01.xy, slot_gradient(uv_dy, 0u) * material_sampling.scale_01.xy);
