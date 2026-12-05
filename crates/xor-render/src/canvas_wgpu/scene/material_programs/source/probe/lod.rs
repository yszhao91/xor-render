//! 仅向诊断源码插入观察写入；不另算LOD、不改变原正式取样函数。
pub(super) fn instrument(declarations: &mut String) -> Result<(), String> {
    const MARKER: &str = "let margin=vec2<f32>";
    for layer in 0..3 {
        let marker = format!("fn ag_terrain_arm_{layer}(");
        let start = declarations.find(&marker).ok_or("诊断缺少原三层ARM函数")?;
        let open = start
            + declarations[start..]
                .find('{')
                .ok_or("原ARM函数没有函数体")?;
        let mut depth = 0;
        let mut end = None;
        for (offset, character) in declarations[open..].char_indices() {
            match character {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(open + offset + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end.ok_or("原ARM函数括号不完整")?;
        let mut body = declarations[start..end].to_owned();
        if body.matches(MARKER).count() != 3 {
            return Err("原ARM取样LOD接点不是三个轴，诊断拒绝猜测".into());
        }
        let mut cursor = 0;
        for axis in ["x", "y", "z"] {
            let at = cursor + body[cursor..].find(MARKER).expect("已验证三个接点");
            let mut observation = format!("probe_lods[{layer}].{axis}=lod;");
            if axis == "y" {
                observation.push_str(&format!("probe_lods[{layer}].w=footprint;"));
            }
            body.insert_str(at, &observation);
            cursor = at + observation.len() + MARKER.len();
        }
        declarations.replace_range(start..end, &body);
    }
    // private变量仅属于本次fragment invocation，不是持久GPU状态或第二资源Owner。
    declarations.push_str("\nvar<private> probe_lods:array<vec4<f32>,3>;\n");
    Ok(())
}
