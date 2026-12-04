//! 主图、AOV、反应域和所有Mask阴影同一概率定义；各view各自产生quad导数。
pub(super) fn apply(mut source: String) -> String {
    source = source.replace("    let uv_dx = dpdx(input.uv);",
        "    let coverage_dx = dpdx(input.coverage_local);\n    let coverage_dy = dpdy(input.coverage_local);\n    let uv_dx = dpdx(input.uv);");
    source = source.replace(
        "material_mask_opacity(material, ",
        "material_coverage_opacity(material, ",
    );
    source = source.replace("apply_alpha_mask(material, coverage);",
        "apply_material_coverage(material, coverage, input.coverage_local, coverage_dx, coverage_dy, input.coverage_seed);");
    // 原所有纹理Grad已先执行；再把实际过滤的概率预乘RGB还原，不改变Hard字节。
    source = source.replace(
        "    let sampled = textureSampleGrad(base_color_texture,",
        "    var sampled = textureSampleGrad(base_color_texture,",
    );
    source.replace("    let sampled_pbr = textureSampleGrad(",
        "    sampled = vec4<f32>(material_coverage_color(material, sampled), sampled.a);\n    let sampled_pbr = textureSampleGrad(")
}
