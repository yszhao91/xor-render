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
    var sample_rgb = select(current.rgb, neighbors.coverage + indirect, neighbors.edge);
    let fallback = vec4<f32>(select(current.rgb, neighbors.rejected + indirect, neighbors.edge), current.a);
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
    // 验证与颜色重建必须使用同一份已对齐的历史纹素坐标，只有通过覆盖重验才换坐标。
    let history_texel = history_position(previous_uv);
    var support = 1.0;
    var history:vec3<f32>;
    if history_taps_valid(history_texel, proxy.id, predicted_distance) {
        history=history_color(history_texel);
    } else if neighbors.edge && motion_pixels<=0.125 && coverage_history(pixel,uv,neighbors.multi_surface) {
        history=textureLoad(previous_color,coverage_tap(pixel),0).rgb;
    } else {
        // 两个运动一致的表面在前后帧均有覆盖，沿用完整双线性足迹。
        // 保留原拒绝路径的当前帧重建核，避免命中时突然加锐。历史占比上限为作者权重的四分之一。
        if !neighbors.edge || neighbors.multi_surface || !proxy.found
            || motion_pixels<=0.125 || motion_pixels>=1.0 { return fallback; }
        if !paired_coverage(history_texel,proxy.id,predicted_distance,neighbors.far_pixel,uv-previous_uv) {
            return fallback;
        }
        history=history_color(history_texel);
        sample_rgb=fallback.rgb;
        support=0.25*(1.0-smoothstep(0.75,1.0,motion_pixels));
    }
    if !finite3(history) { return fallback; }
    // 将直接光邻域整体平移到当前间接光，避免平坦接收面把反射色裁掉。
    let shift = ycocg(indirect);
    // 细叶在 3×3 内常只有一个高亮样本，普通方差盒会把合法覆盖色逐相位挤掉。
    // 身份、深度及反应遮罩已通过时，静止轮廓放宽到真实邻域范围，运动后回到原方差盒。
    let still_edge = select(0.0, 1.0 - smoothstep(0.0, 0.125, motion_pixels), neighbors.edge);
    let sigma = taa.response.y * neighbors.deviation;
    let lower = shift + mix(max(neighbors.lower, neighbors.mean - sigma), neighbors.lower, still_edge);
    let upper = shift + mix(min(neighbors.upper, neighbors.mean + sigma), neighbors.upper, still_edge);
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
    // 仅对通过身份、遮挡、透明和深度检查的静止轮廓，减轻相位明暗差造成的历史降权。
    // 发生运动、旧色被裁剪或大的光照跳变时恢复完整响应。
    let stable_edge = select(0.0, 1.0, neighbors.edge)
        * (1.0 - smoothstep(0.0, 0.75, motion_pixels))
        * (1.0 - smoothstep(0.0, 0.12, mismatch))
        * (1.0 - smoothstep(0.35 + 0.20 * still_edge, 0.65 + 0.18 * still_edge, difference));
    // 相位改变可让同一静止轮廓在前后两次采样中一明一暗。若新旧足迹均已
    // 通过检查且历史未被裁剪，不再因这一次亮度差二次削弱历史，仍受作者权重上限约束。
    let weight = support * confidence * taa.response.x * exp(-motion_pixels / taa.response.w)
        * (1.0 - clamp(difference, 0.0, 1.0) * (1.0 - stable_edge));
    let resolved = mix(sample_rgb, history, weight);
    if !finite3(resolved) { return fallback; }
    return vec4<f32>(resolved, current.a);
}
