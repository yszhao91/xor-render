//! 完整微高度图的后备材质读取。判断使用当前片元已通过有限值校验的连接位，
//! 不能只根据图中存在某个节点推断有效。所有梯度仍在分支外计算。
pub(in crate::canvas_wgpu::scene) fn apply(source: &mut String) {
    let Some((_, body)) = source.split_once("@fragment fn fs_surface(") else {
        return;
    };
    // 模板或自定义入口不匹配时保留原路径，不触及 fs_scene 和材质图自身的取样。
    let base = "sampled = textureSampleGrad(base_color_texture,";
    let reads = "let reads = material_reads();";
    if !body.contains("var sampled = vec4<f32>(1.0);")
        || !body.contains("author_result.connected&16u")
        || !body.contains("terrain_frame,original_normal,front")
        || body.matches(base).count() != 1
        || body.matches(reads).count() != 1
    {
        return;
    }
    let start = source.len() - body.len();
    let mut body = source.split_off(start);
    // 基色 alpha 仍可能作为裁剪、概率覆盖或薄片透光。调试与不受光材质读原始贴图。
    guard(&mut body,base,
        "debug_view_mode()!=0u || material.flags.x>0.5 || material.flags.w != -1.0 || material.coverage.x==1u || material.coverage.w==1u || (author_result.connected&1u)==0u",
        "");
    // ORM 共图的红通道和独立 AO 分开判定。只有三个连接都有效时才跳过共图读取。
    body = body.replacen(
        reads,
        r#"let ag_input_reads=material_reads();
    let ag_lit=debug_view_mode()==0u && material.flags.x<=0.5;
    let ag_override_ao=ag_lit && (author_result.connected&16u)!=0u;
    let ag_override_pbr=ag_lit && (author_result.connected&6u)==6u &&
        (ag_override_ao || (ag_input_reads&4u)==0u);
    let reads=ag_input_reads & ~select(0u,6u,ag_override_ao) & ~select(0u,1u,ag_override_pbr);"#,
        1,
    );
    // 真正的精细地形法线存在且图法线已接管时，无需为被覆盖的普通切线法线建帧、取样。
    let normal = "let normal_surface = surface_normal_and_frame(";
    if body.contains(normal) && body.contains("if (author_result.connected&32u)==0u") {
        guard(
            &mut body,
            normal,
            "!terrain_frame.fine || (author_result.connected&32u)==0u",
            "var normal_surface=SurfaceNormalResult();",
        );
    }
    // 无贴图矩的质量路径直接计算 original_normal。精细地形底法线已替代它，
    // 这里没有其它法线消费者。即使图连接无效，也仍以原地形基底作为回退。
    let fallback = "let original_normal = surface_normal(";
    if body.matches(fallback).count() == 1 && body.matches("original_normal").count() == 2 {
        guard(
            &mut body,
            fallback,
            "!terrain_frame.fine",
            "var original_normal=vec3<f32>(0.0);",
        );
    }
    source.push_str(&body);
}

/// 只包围已经生成的单条取样语句，保留原槽、梯度与精度。
fn guard(body: &mut String, marker: &str, condition: &str, init: &str) {
    let start = body.find(marker).unwrap();
    let end = start + body[start..].find(';').unwrap() + 1;
    let (declaration, statement) = if marker.starts_with("let ") {
        (init, &body[start + 4..end])
    } else {
        ("", &body[start..end])
    };
    let guarded = format!("{declaration} if {condition} {{ {statement} }}");
    body.replace_range(start..end, &guarded);
}
