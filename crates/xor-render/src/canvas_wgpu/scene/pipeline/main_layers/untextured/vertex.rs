//! 只收窄无贴图主图的 VS 与 FS 边界。原 SceneInput/SceneOutput 仍归共享的几何和着色核所有。
//! 生成时保留所有未明确排除的字段，包括属性实例、概率覆盖、交互和逐样本修饰。
pub(super) fn narrow(source: &mut String) {
    let mut additions = String::new();
    for (ty, name) in [("SceneInput", "BasicInput"), ("SceneOutput", "BasicOutput")] {
        let (_, fields) = source
            .split_once(&format!("struct {ty} {{"))
            .expect("内建接口");
        let fields = fields.split_once('}').unwrap().0;
        let mut expand = Vec::new();
        let mut pack = Vec::new();
        additions.push_str(&format!("\nstruct {name} {{\n"));
        for line in fields
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with('@'))
        {
            let field = line
                .split_once(':')
                .unwrap()
                .0
                .split_whitespace()
                .last()
                .unwrap();
            match field {
                "uv" | "tangent" => expand.push("vec4f(0.0)".to_owned()),
                "bitangent" => expand.push("vec3f(0.0)".to_owned()),
                _ => {
                    additions.push_str(line);
                    additions.push('\n');
                    let access = format!("v.{field}");
                    pack.push(access.clone());
                    expand.push(access);
                }
            }
        }
        additions.push_str("}\n");
        additions.push_str(&format!(
            "fn expand_{name}(v: {name}) -> {ty} {{ return {ty}({}); }}\n",
            expand.join(", ")
        ));
        if name == "BasicOutput" {
            additions.push_str(&format!(
                "fn pack_output(v: {ty}) -> {name} {{ return {name}({}); }}\n",
                pack.join(", ")
            ));
        }
    }
    for entry in ["vs_scene", "vs_scene_visible"] {
        let signature = format!("fn {entry}(input: SceneInput) -> SceneOutput {{");
        if !source.contains(&signature) {
            assert_eq!(entry, "vs_scene_visible");
            continue;
        }
        // 直接入口必须显式使用 builtin 标量，保留 DX12 first_instance 修正。
        let new = format!(
            "fn {entry}(vertex: BasicInput) -> BasicOutput {{\n    let input = expand_BasicInput(vertex);"
        );
        let start = source.find(&signature).unwrap();
        let end = start + source[start..].find('}').unwrap();
        let body = source[start..end]
            .replace(&signature, &new)
            .replace("input.instance_slot", "vertex.instance_slot")
            .replace(
                "return scene_vertex(input, ",
                "return pack_output(scene_vertex(input, ",
            );
        let tail = body.strip_suffix(");\n").expect("主图顶点返回");
        source.replace_range(start..end, &format!("{tail}));\n"));
    }
    let signature = "fn fs_scene(input: SceneOutput,";
    assert_eq!(source.matches(signature).count(), 1);
    *source = source.replace(signature, "fn fs_scene(vertex: BasicOutput,");
    let start = source.find("fn fs_scene(").unwrap();
    let body = start + source[start..].find('{').unwrap() + 1;
    source.insert_str(body, "\n    let input = expand_BasicOutput(vertex);");
    source.push_str(&additions);
}
