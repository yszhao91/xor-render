// 使用预先计算的梯度，矩或法线足迹只对通过覆盖的片元求值。
    let normal_surface = surface_normal_and_frame(input, material, front, slot_gradient(uv_dx, 1u), slot_gradient(uv_dy, 1u), world_dx, world_dy);
    var normal = normal_surface.normal;
    let texture_variance = surface_texture_normal_variance(input, material, normal_surface,
        slot_gradient(uv_dx, 1u), slot_gradient(uv_dy, 1u));
