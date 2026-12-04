//! 原始字只重解释，不以f32()/i32()数值转换代替bitcast；阶段仍共同核负责。
use super::*;
const BITS: [u32; 4] = [0x3f800000, 0xc0200000, 0x00800000, 0x7f7fffff];
#[test]
fn all_32bit_scalar_vector_bitcasts_fold_in_the_common_evaluator_at_baseline_zero() {
    let mut declarations = String::new();
    let mut body = String::new();
    let mut expected = Vec::new();
    let mut id = 0;
    for input in ["f32", "i32", "u32"] {
        for target in ["f32", "i32", "u32"] {
            for width in 1..=4 {
                let args = BITS[..width]
                    .iter()
                    .map(|word| match input {
                        "f32" => format!("bitcast<f32>({word}u)"),
                        "i32" => format!("i32({word}u)"),
                        _ => format!("{word}u"),
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                let value = if width == 1 {
                    args
                } else {
                    format!("vec{width}<{input}>({args})")
                };
                let target = if width == 1 {
                    target.to_string()
                } else {
                    format!("vec{width}<{target}>")
                };
                declarations.push_str(&format!("const C{id}=bitcast<{target}>({value});"));
                for (lane, word) in BITS[..width].iter().enumerate() {
                    let suffix = if width == 1 {
                        String::new()
                    } else {
                        format!("[{}]", lane)
                    };
                    body.push_str(&format!(
                        "output[{}]=bitcast<u32>(C{id}{suffix});",
                        expected.len()
                    ));
                    expected.push(*word);
                }
                id += 1;
            }
        }
    }
    assert_eq!(id, 36);
    assert_eq!(
        words(&native(&native_output(&declarations, &body))),
        expected
    );
}
#[test]
fn python_bitcast_templates_preserve_const_override_and_runtime_shapes() {
    for (input, prefix) in [("f32", "vec"), ("i32", "ivec"), ("u32", "uvec")] {
        for (target, target_prefix) in [("f32", "vec"), ("i32", "ivec"), ("u32", "uvec")] {
            for width in 1..=4 {
                let component = if width == 1 { "" } else { ".x" };
                let arg = match input {
                    "f32" => "1.0".to_string(),
                    "i32" => "i32(1065353216)".to_string(),
                    _ => "u32(1065353216)".to_string(),
                };
                let value = if width == 1 {
                    arg
                } else {
                    format!("{prefix}{width}({arg})")
                };
                let template = if width == 1 {
                    target.to_string()
                } else {
                    format!("{target_prefix}{width}")
                };
                let declaration = format!(
                    "V:u32=override(bitcast[u32](bitcast[{template}]({value}){component}),id=7)\n"
                );
                assert_eq!(
                    words(&python(&python_output(&declaration, "    output[0]=V\n"))),
                    [0x3f800000]
                );
                let value = if width == 1 {
                    "source[0]".to_string()
                } else {
                    format!("uvec{width}(source[0])")
                };
                let source =
                    "source:array[u32]=storage(group=0,binding=0,access=\"read\")\n".to_string();
                python(&python_output(
                    &source,
                    &format!(
                        "    output[0]=bitcast[u32](bitcast[{template}]({value}){component})\n"
                    ),
                ));
            }
        }
    }
}
#[test]
fn bitcast_invalid_templates_and_types_keep_original_utf8_author_location() {
    for call in [
        "bitcast(1.0)",
        "bitcast[f32,u32](u32(1))",
        "bitcast[bool](u32(1))",
        "bitcast[mat2](u32(1))",
        "bitcast[f32](True)",
        "bitcast[vec3](uvec2(1))",
        "bitcast[f32](uvec2(1))",
        "bitcast[f32](u32(1),u32(2))",
        "bitcast[f32](value=u32(1))",
    ] {
        let source = format!(
            "# 中文前缀\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value={call}\n"
        );
        let error =
            compile_python_module(&source, "中文/位转换.xsl", &Default::default()).unwrap_err();
        assert_eq!(error.filename, "中文/位转换.xsl");
        assert_eq!(error.line, 4, "{call}: {error}");
    }
}
#[test]
fn user_named_helpers_keep_precedence_and_surface_uses_the_same_bitcast_owner() {
    python(&python_output(
        "def bitcast(x:f32)->f32:\n    return x+2.0\n",
        "    output[0]=u32(bitcast(1.0))\n",
    ));
    let p=crate::compile_python("def material():\n    value=bitcast[f32](bitcast[u32](uv().x))\n    return surface(roughness=ldexp(value,i32(1)),emissive=vec3(f32(dot4U8Packed(u32(0),u32(0)))))\n","同核Surface.xsl").unwrap();
    assert!(p.as_wgsl().is_some());
}
