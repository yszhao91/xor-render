//! 只替换唯一环境函数的baseDiffuse；Direct/图/Alpha/涂层/Sheen仍共用旧算法。
#[cfg(test)]
mod tests;
pub(in crate::canvas_wgpu::scene::pipeline) fn apply(mut source: String, family: usize) -> String {
    // 只匹配三角Surface的首次采样；不绑定LF/CRLF检出格式，Native作者色无此采样。
    let load = "let sampled = textureSampleGrad(base_color_texture,";
    assert_eq!(source.matches(load).count(), 1);
    source = source.replace(
        load,
        "initialize_lightmap(input, material);\n    let sampled = textureSampleGrad(base_color_texture,",
    );
    let transmission = if family & 4 != 0 {
        "*(1.0-glass_diffuse_transmission)"
    } else {
        ""
    };
    let preview = format!(
        "lightmap_radiance*reflectance*lightmap_preview_diffuse_weight(reflectance,no_v,metallic,optics)*occlusion{transmission}"
    );
    if family & 64 != 0 {
        let end = format!(
            "return preview+(specular*energy+diffuse*diffuse_weight*reflectance{transmission})*occlusion;"
        );
        assert_eq!(source.matches(end.as_str()).count(), 1);
        let change = format!(
            "if lightmap_active {{preview=vec3<f32>(0.0);diffuse=lightmap_radiance;if mode<1.5||strength==0.0 {{diffuse_weight=lightmap_preview_diffuse_weight(reflectance,no_v,metallic,optics);}}}}\n    return preview+(specular*energy+diffuse*diffuse_weight*reflectance{transmission})*occlusion;"
        );
        source = source.replace(&end, &change);
    } else {
        let mode = "if mode < 0.5 {";
        assert_eq!(source.matches(mode).count(), 1);
        source = source.replace(mode, &format!("{mode}\n        let no_v=dot(normal,view);if lightmap_active && no_v>0.0 {{return {preview};}}"));
        let early = "if mode < 1.5 || strength == 0.0 || no_v <= 0.0 {";
        assert_eq!(source.matches(early).count(), 1);
        source = source.replace(
            early,
            &format!("{early}\n        if lightmap_active && no_v>0.0 {{return {preview};}}"),
        );
        // 此处energy/diffuse_weight已由原DFG和specular计算，不再另积分或clamp。
        let marker = "    // glTF 2.0.1及Khronos Sample Renderer";
        assert_eq!(source.matches(marker).count(), 1);
        let branch = format!(
            "    if lightmap_active {{return (strength*specular*energy+lightmap_radiance*diffuse_weight*reflectance{transmission})*occlusion;}}\n{marker}"
        );
        source = source.replace(marker, &branch);
    }
    source.push_str(include_str!("../shaders/lightmap.wgsl"));
    source
}
