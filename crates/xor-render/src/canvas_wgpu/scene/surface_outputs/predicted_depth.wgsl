// 与真实motion共用previous_clip；不以当前深度冒充上一提交的表面深度。
fn predicted_previous_depth(previous_clip: vec4<f32>, valid: u32) -> f32 {
    if valid == 0u || !all(previous_clip == previous_clip)
        || !all(abs(previous_clip) <= vec4<f32>(3.402823466e38))
        || previous_clip.w <= 0.0 { return 0.0; }
    let previous_depth = previous_clip.z / previous_clip.w;
    if !(previous_depth >= 0.0 && previous_depth <= 1.0) { return 0.0; }
    // 真实far0合法；coverage/valid仍由同一个最近样本的motion和ID决定。
    return previous_depth;
}
