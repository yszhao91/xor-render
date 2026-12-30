//! 默认光学直射入口只取实际消费的字段。保留光照层、行号检查、面向与双面漫透。
pub(super) fn specialize(source: &mut String) {
    // 双轮同场实测显示，显式指针逐字段读取反而拖慢了主图。保留原行加载让驱动消除死字段。
    if !cfg!(debug_assertions) {
        return;
    }
    // 混合材质的逐像素回归拒绝了薄片折叠。默认不改写生产 WGSL。
    if let Ok(mode) = std::env::var("XOR_RENDER_SUN_COST") {
        super::uniforms::specialize(source, &mode);
    }
    let mode = std::env::var("XOR_RENDER_HDR_STUDY").unwrap_or_default();
    if mode.is_empty() && std::env::var_os("XOR_RENDER_FIELD_READS").is_none() {
        return;
    }
    project(source, &mode);
}

fn project(source: &mut String, mode: &str) {
    let pos = source
        .rfind("@fragment fn fs_scene(")
        .expect("直射片元入口");
    let mut fs = source.split_off(pos);
    let load = "let material = load_material_slot(input.route & 0x7fffffffu);";
    assert_eq!(fs.matches(load).count(), 1);
    fs = fs.replace(
        load,
        r#"let slot = input.route & 0x7fffffffu;
    if !material_slot_valid(slot) { discard; }
    let material = &material_parameters[slot];"#,
    );
    // 默认光学由批次合同保证。其余入口照常处理显式 IOR 和高光扩展。
    assert_eq!(fs.matches("material_specular(material)").count(), 1);
    fs = fs
        .replace(
            "material_specular(material)",
            "SpecularSurface(vec3f(0.04),vec3f(1.0),false)",
        )
        .replace("material.", "(*material).");
    // 仅供开发构建做片元成本分解。保持原有 VS、深度测试、几何和 HDR 格式。
    let stop = match mode {
        "constant" | "depth" => Some(("let variance", "vec4f(1.0)")),
        "row" => Some(("let emissive", "(*material).base_color")),
        "inputs" => Some((
            "let face",
            "vec4f(encode_hdr((*material).base_color.rgb + emissive + (*material).pbr.xyz),1.0)",
        )),
        "vectors" => Some((
            "var lit",
            "vec4f(encode_hdr(base + emissive + normal*roughness + view*metallic),1.0)",
        )),
        _ => None,
    };
    if let Some((marker, color)) = stop {
        fs.truncate(fs.find(marker).expect("直射分段标记"));
        fs.push_str(&format!("return {color};\n}}\n"));
    }
    source.push_str(&fs);
}

#[test]
fn projected_reads_preserve_bounds_and_optics() {
    let mut body = include_str!("../sunlight.wgsl").to_owned();
    project(&mut body, "");
    assert!(body.contains("!material_slot_valid(slot) { discard; }"));
    for field in ["coverage", "base_color", "emissive", "flags", "pbr"] {
        assert!(body.contains(&format!("(*material).{field}")));
    }
    assert!(body.contains("evaluate_light("));
    assert!(!body.contains("load_material_slot("));
}
