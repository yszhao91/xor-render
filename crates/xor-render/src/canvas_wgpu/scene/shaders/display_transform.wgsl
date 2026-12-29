// 场景工具色和Post共用唯一显示曲线；保留原ACES拟合表达式顺序。
fn aces(color: vec3<f32>) -> vec3<f32> {
    let a = 2.51; let b = 0.03; let c = 2.43; let d = 0.59; let e = 0.14;
    return clamp((color * (a * color + b)) / (color * (c * color + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}
// Khronos PBR Neutral。最暗通道决定黑位，峰值控制三通道共享的压缩比例。
// 输入为已曝光的非负线性色。来源 github.com/KhronosGroup/ToneMapping/PBR_Neutral。
fn neutral_display(linear: vec3<f32>) -> vec3<f32> {
    let floor_value = min(linear.x, min(linear.y, linear.z));
    let black = select(0.04, floor_value * (1.0 - 6.25 * floor_value), floor_value < 0.08);
    let rgb = linear - black;
    let peak = max(rgb.x, max(rgb.y, rgb.z));
    if peak <= 0.76 { return rgb; }
    let compressed = 1.0 - (0.24 * 0.24) / (peak - 0.52);
    let saturation = 1.0 / (1.0 + 0.15 * (peak - compressed));
    return mix(vec3<f32>(compressed), rgb * (compressed / peak), saturation);
}

// 映射编号同时用于资产包、主图和调试工具。目标附件负责一次 sRGB 编码。
fn display_transform(color: vec3<f32>, exposure: f32, mode: u32) -> vec3<f32> {
    let exposed = color * exp2(exposure);
    if mode == 1u { return exposed / (vec3<f32>(1.0) + exposed); }
    if mode == 2u { return saturate(exposed); }
    if mode == 3u { return neutral_display(exposed); }
    return aces(exposed);
}
