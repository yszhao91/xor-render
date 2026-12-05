struct MaterialParams {
    base_color: vec4<f32>,
    emissive: vec4<f32>,
    pbr: vec4<f32>,
    flags: vec4<f32>,
    // 实际参数表追加16B，基础四列offset不变。
    coat: vec4<f32>,
    // Material ABI4/112B；IOR与presence不占用原normal尺度/位。
    specular: vec4<f32>,
    optics: vec4<f32>,
    // Material ABI5/144B；覆盖Alpha仍独立保留原flags.w。
    transmission: vec4<f32>,
    attenuation: vec4<f32>,
    // ABI6/176B；前144B保持旧域，显式零层存在独立于强度。
    anisotropy: vec4<f32>,
    sheen: vec4<f32>,
    // ABI7/192B；旧176B各字段偏移不变。
    lightmap_atlas: vec4<f32>,
    // ABI8独立208B，保192B前缀；mode/原cutoff位/原factor位/保留。
    coverage: vec4<u32>,
    // ABI9/224B；真实参数银行的cell范围和布局交叉检查。
    named_parameters: vec4<u32>,
}
