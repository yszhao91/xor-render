//! 独立导数只加前端语法入口，效果与一致性仍由同一Naga/公共分析和特化合同拥有。
use super::*;
#[test]
fn independent_python_derivatives_keep_scalar_and_vector_types_and_effects() {
    for name in ["dpdx", "dpdy", "fwidth"] {
        for vector in ["uv()", "vec3(uv(),0.5)", "vec4(uv(),0.5,1.0)"] {
            let source = format!(
                "def material():\n    vector = {name}({vector})\n    scalar = {name}(uv().x)\n    return surface(base_color=vec3(vector.x,vector.y,scalar))\n"
            );
            let program = crate::compile_python(&source, "derivative.xsl").unwrap();
            let reflection = program.as_wgsl().unwrap().reflection();
            assert!(reflection.has_derivatives && reflection.stages.fragment);
            assert!(!reflection.stages.compute && !reflection.stages.vertex);
            assert!(program.requires_specialization());
        }
    }
}
#[test]
fn real_gradients_precede_varying_branch_and_explicit_texture_sampling() {
    let program = compile(
        r#"
def material():
    coord = uv()
    dx = dpdx(coord)
    dy = dpdy(coord)
    width = fwidth(coord.x)
    color = vec3(0.0)
    if coord.x > 0.5:
        color = texture_grad("base_color",coord,dx,dy).rgb
    return surface(base_color=color,roughness=width)
"#,
    );
    assert_eq!(program.texture_mask(), 1);
    assert_eq!(program.as_wgsl().unwrap().reflection().default_uv_mask, 0);
    assert!(program.requires_specialization());
}
#[test]
fn derivative_calls_in_varying_branch_point_to_original_author_line() {
    for name in ["dpdx", "dpdy", "fwidth"] {
        let source = format!(
            "def material():\n    value = 0.0\n    if uv().x > 0.5:\n        value = {name}(uv().x)\n    return surface(roughness=value)\n"
        );
        let error = crate::compile_python(&source, "derivative-branch.xsl").unwrap_err();
        assert_eq!(error.filename, "derivative-branch.xsl");
        assert_eq!(error.line, 4, "{error}");
        assert!(error.message.contains("非一致控制流"), "{error}");
    }
}
#[test]
fn derivatives_reject_definition_contexts_and_non_float_inputs() {
    for name in ["dpdx", "dpdy", "fwidth"] {
        reject(
            &format!("VALUE = {name}(1.0)\ndef material():\n    return surface()"),
            "定义期常量",
        );
        reject(
            &format!(
                "def value(x={name}(1.0)):\n    return x\ndef material():\n    return surface(roughness=value())"
            ),
            "定义期常量",
        );
        for value in ["1", "True", "ivec2(1)", "mat2(1.0)"] {
            reject(
                &format!("def material():\n    value = {name}({value})\n    return surface()"),
                "f32标量或浮点向量",
            );
        }
    }
}
