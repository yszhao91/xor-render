//! 基础主图复用原 BRDF 与累加顺序，只有本帧已知为零或单位值的工作可省略。
pub(super) fn eligible(source: &str) -> bool {
    source.contains("var<uniform> environment:")
        && !source.contains("probe_header")
        && !source.contains("fn xor_study(")
}

/// 只改主图函数的局部赋值，零天气的粗糙度、法线、基色、光照叠加和输出编码仍用原表达式。
pub(super) fn specialize(source: &mut String) {
    let start = source.find("fn fs_scene(").expect("基础主图");
    let end = start + source[start..].find("\n}").expect("主图终点");
    let mut body = source[start..end].to_owned();
    // 单独保留严格资格检查，材质透明、编辑调试、探针、局部灯等情况不得漏算。
    let (gate, _) = include_str!("../direct_only.wgsl")
        .split_once("    if direct_only &&")
        .expect("直射资格");
    let offset = body.find("    let deposition =").expect("覆盖与导数之后");
    body.insert_str(offset, gate);
    body.insert_str(offset+gate.len(),r#"    let dry_receiver = direct_only && material.flags.x <= 0.5 && material.flags.w == -1.0 &&
        material.coverage.w != 1u && material_reads() == 0u;
"#);
    // 原阴影与云影在此条件下已各自返回 1。保留太阳支撑域和同一条 evaluate_light。
    for (name, expression, identity) in [
        (
            "deposition",
            "let deposition = weather_deposition(",
            "vec4f(0.0)",
        ),
        ("lit", "var lit = indirect_environment(", "vec3f(0.0)"),
        (
            "receiver_visibility",
            "let receiver_visibility = shadow_visibility(",
            "1.0",
        ),
        (
            "shadow",
            "let shadow = receiver_visibility * cloud_shadow_visibility(",
            "1.0",
        ),
    ] {
        let i = body.find(expression).expect("基础光照表达式");
        let j = i + body[i..].find(';').unwrap() + 1;
        let original = body[i..j].split_once(" = ").unwrap().1;
        let replacement =
            format!("var {name} = {identity}; if !dry_receiver {{ {name} = {original} }}");
        body.replace_range(i..j, &replacement);
    }
    let local = body
        .find("    lit = local_lighting(")
        .expect("局部光与雾之前");
    body.insert_str(
        local,
        "    if dry_receiver { return vec4<f32>(encode_hdr(lit), alpha); }\n",
    );
    source.replace_range(start..end, &body);
}
