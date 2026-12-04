//! 全名单按真实typed入口编译；GPU数值由独立Host矩阵另验，不能用Naga通过冒执行。
use super::*;
#[test]
fn hyperbolic_fma_quantize_scalar_and_vector_shapes_preserve_const_override_runtime() {
    for ty in ["f32", "vec2", "vec3", "vec4"] {
        for (name, arity, constant) in [
            ("cosh", 1, 0.0),
            ("sinh", 1, 0.0),
            ("tanh", 1, 0.0),
            ("acosh", 1, 1.0),
            ("asinh", 1, 0.0),
            ("atanh", 1, 0.0),
            ("fma", 3, 0.5),
            ("quantizeToF16", 1, 0.5),
        ] {
            let args = std::iter::repeat_n(format!("{ty}(source[0])"), arity)
                .collect::<Vec<_>>()
                .join(",");
            let component = if ty == "f32" { "" } else { ".x" };
            python(&format!(
                "source:array[f32]=storage(group=0,binding=0,access=\"read\")\noutput:array[f32]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]={name}({args}){component}\n"
            ));
            let args = std::iter::repeat_n(format!("{ty}({constant})"), arity)
                .collect::<Vec<_>>()
                .join(",");
            python(&format!(
                "V:f32=override({name}({args}){component})\noutput:array[f32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=V\n"
            ));
        }
    }
}
#[test]
fn new_intrinsics_reject_incorrect_arity_type_width_and_refract_eta() {
    for call in [
        "cosh(i32(1))",
        "fma(1.0,vec2(1.0),1.0)",
        "reflect(1.0,1.0)",
        "refract(vec2(1.0),vec2(1.0),vec2(0.5))",
        "pack4x8unorm(vec3(1.0))",
        "pack4xI8(uvec4(1))",
        "unpack2x16float(i32(0))",
        "select(1.0,2.0,ivec2(1))",
        "select(vec2(1.0),vec3(2.0),True)",
        "fma(1.0,2.0)",
    ] {
        let source =
            format!("@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value={call}\n");
        assert!(
            compile_python_module(&source, "类型错误.xsl", &Default::default()).is_err(),
            "{call}"
        );
    }
}
#[test]
fn coarse_fine_derivatives_keep_fragment_only_and_control_uniformity() {
    for name in [
        "dpdxCoarse",
        "dpdyCoarse",
        "fwidthCoarse",
        "dpdxFine",
        "dpdyFine",
        "fwidthFine",
    ] {
        for ty in ["f32", "vec2", "vec3", "vec4"] {
            let component = if ty == "f32" { "" } else { ".x" };
            let body = format!("{name}({ty}(p.x)){component}");
            let source = format!(
                "@fragment()\ndef fs(p:builtin[vec4,\"position\"])->location[vec4,0]:\n    return vec4({body})\n"
            );
            let program = python(&source);
            assert_eq!(
                program.reflection().entries[0].stage,
                ShaderModuleStage::Fragment
            );
            let source = format!(
                "@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value={name}(1.0)\n"
            );
            assert!(compile_python_module(&source, "阶段错误.xsl", &Default::default()).is_err());
        }
        let source = format!(
            "@fragment()\ndef fs(p:builtin[vec4,\"position\"])->location[vec4,0]:\n    if p.x>1.0:\n        return vec4({name}(p.x))\n    return vec4(0.0)\n"
        );
        assert!(compile_python_module(&source, "分歧导数.xsl", &Default::default()).is_err());
    }
}

#[test]
fn surface_adapter_uses_the_same_typed_numeric_and_derivative_owners() {
    let program=crate::compile_python("def material():\n    packed=pack2x16float(vec2(uv().x,0.5))\n    restored=unpack2x16float(packed)\n    normal=reflect(vec3(uv(),1.0),vec3(0.0,0.0,1.0))\n    return surface(roughness=dpdxFine(restored.x),emissive=normal+vec3(cosh(uv().x)))\n","Surface数值.xsl").unwrap();
    assert!(program.requires_specialization());
    let reflected = program.as_wgsl().unwrap().reflection();
    assert!(reflected.has_derivatives && reflected.stages.fragment);
}
#[test]
fn user_helpers_keep_precedence_over_native_names() {
    python(
        "def cosh(value:f32)->f32:\n    return value+2.0\noutput:array[f32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=cosh(0.5)\n",
    );
}
