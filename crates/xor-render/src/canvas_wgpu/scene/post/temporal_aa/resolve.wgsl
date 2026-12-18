// Godot4.6/UnityHDRP17.0.3与CGF2020的重投影/验证/邻域裁剪原则；独立WGSL实现。
@fragment fn fs_temporal_aa(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = current_pixel(vec2<i32>(position.xy));
    let direct = textureLoad(current_color, pixel, 0);
    if taa.response.x == 0.0 || !finite3(direct.rgb) { return direct; }
    // 只从当前线性光照采样，不让上一帧的间接光递归成为光源。
    let indirect = bounce(pixel, direct.rgb);
    let current = vec4<f32>(direct.rgb + indirect, direct.a);
    // first/rejected/nonTAA view均精确写current，不把未初始化历史当颜色。
    if taa.flags.x == 0u || !finite3(current.rgb) { return current; }
    let neighbors = neighborhood(pixel);
    // 真实Blend或工具线覆盖优先保current；无alpha/ID推测，不能虚构透明motion。
    if neighbors.reactive > 0.0 || !finite3(neighbors.mean)
        || !finite3(neighbors.deviation) || !finite3(neighbors.lower)
        || !finite3(neighbors.upper) { return current; }
    let uv = local_uv(position.xy);
    let proxy = neighbors.proxy;
    // 历史不合格时也按本帧相位重建轮廓。透明覆盖、首帧、CAD 已在上方原样返回。
    let sample_rgb = select(current.rgb, neighbors.coverage + indirect, neighbors.edge);
    let fallback = vec4<f32>(sample_rgb, current.a);
    var previous_uv = uv;
    var motion_pixels = 0.0;
    var predicted_distance = 0.0;
    if proxy.found {
        let motion = textureLoad(current_motion,proxy.pixel,0);
        if motion.w < 0.5 || motion.z < 0.5 || !finite2(motion.xy) { return fallback; }
        let velocity = physical_motion(motion.xy);
        previous_uv = uv - velocity;
        if !in_view(previous_uv) { return fallback; }
        // 验证所有非零权重历史采样，一并覆盖原来的最近样本检查。
        let predicted = textureLoad(predicted_depth, proxy.pixel, 0).r;
        predicted_distance = view_depth(predicted);
        if !finite(predicted_distance) { return fallback; }
        motion_pixels = length(velocity * taa.current_rect.zw);
    } else {
        let sky = sky_previous_uv(uv);
        if sky.z == 0.0 { return fallback; }
        previous_uv = uv - physical_motion(uv - sky.xy);
        if !in_view(previous_uv) { return fallback; }
        motion_pixels = length((uv - previous_uv) * taa.current_rect.zw);
    }
    if !history_taps_valid(previous_uv, proxy.id, predicted_distance) { return fallback; }
    var history = history_color(previous_uv);
    if !finite3(history) { return fallback; }
    // 将直接光邻域整体平移到当前间接光，避免平坦接收面把反射色裁掉。
    let shift = ycocg(indirect);
    let lower = shift + max(neighbors.lower, neighbors.mean - taa.response.y * neighbors.deviation);
    let upper = shift + min(neighbors.upper, neighbors.mean + taa.response.y * neighbors.deviation);
    // 先计算裁剪前的偏差。风吹叶片与云影可能明度接近而色度不同，
    // 只比较裁剪后的明度会把超出当前邻域的旧色误当成稳定样本。
    let previous_ycc = ycocg(history);
    let bounded = clamp(previous_ycc, lower, upper);
    let clipped = abs(previous_ycc - bounded);
    let scale = max(abs(previous_ycc.x) + abs(bounded.x), 1e-5);
    let mismatch = max(clipped.x, length(clipped.yz)) / scale;
    // 静态几何保留原抖动收敛。背景没有云层运动矢量，始终检查裁剪幅度。
    let motion_response = select(1.0, smoothstep(1.0, 3.0, motion_pixels), proxy.found);
    let confidence = 1.0 - motion_response * smoothstep(0.04, 0.28, mismatch);
    history = rgb(bounded);
    // 曝光在Tone阶段，历史和current使用同HDR存储单位，不二次乘曝光。
    let current_luma = ycocg(sample_rgb).x;
    let history_luma = ycocg(history).x;
    let difference = abs(current_luma - history_luma)
        / max(abs(current_luma) + abs(history_luma), 1e-6);
    let weight = confidence * taa.response.x * exp(-motion_pixels / taa.response.w)
        * (1.0 - clamp(difference, 0.0, 1.0));
    let resolved = mix(sample_rgb, history, weight);
    if !finite3(resolved) { return fallback; }
    return vec4<f32>(resolved, current.a);
}
