//! 真实half类型仍经公开Module→共同Stage/Layout；这里不宣称GPU或物理16位ALU。
use crate::{frontend::compile_python_module, shader_module::*};
use std::sync::Arc;
mod bitcast;
mod math;
fn options() -> ShaderModuleOptions {
    ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(
            naga::valid::Capabilities::SHADER_FLOAT16.bits(),
        )
        .unwrap(),
        ..Default::default()
    }
}
fn compile(source: &str) -> Arc<CompiledShaderModule> {
    compile_python_module(source, "半精度/作者.xsl", &options())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
}
fn reject(source: &str) -> crate::XslDiagnostic {
    compile_python_module(source, "半精度/作者.xsl", &options()).unwrap_err()
}
const KERNEL: &str = r#"enable("f16")
data:array[f16,8]=storage(group=0,binding=0,access="read_write")
shared_values:array[f16,8]=workgroup()
def transform(x:f16)->f16:
    return x * f16(.5) + f16(.25)
@compute(workgroup_size=(8,1,1))
def main(lane:builtin[u32,"local_invocation_index"])->None:
    shared_values[lane]=transform(data[lane])
    workgroup_barrier()
    data[lane]=shared_values[u32(7)-lane]
"#;
#[test]
fn half_storage_workgroup_helpers_and_shared_barrier_keep_two_byte_types() {
    let p = compile(KERNEL);
    assert_eq!(p.target(), options().target);
    assert!(p.source().starts_with("enable f16;\n"));
    let ShaderModuleResourceKind::Buffer { layout, .. } = &p.reflection().resources[0].kind else {
        panic!("真实buffer")
    };
    assert_eq!(layout.minimum_size, Some(16));
    assert_eq!(p.reflection().entries[0].workgroup_storage_bytes, Some(16));
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    assert!(stage.naga29_module().types.iter().any(|(_, t)| matches!(
        t.inner,
        naga::TypeInner::Scalar(naga::Scalar {
            kind: naga::ScalarKind::Float,
            width: 2
        })
    )));
}
#[test]
fn half_scalar_vectors_division_and_select_are_not_implicitly_promoted_to_float() {
    let p = compile(
        r#"enable("f16")
output:array[f16,4]=storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    a=vec2h(f16(1),f16(2))
    b=vec3h(a,f16(3))
    c=vec4h(b,f16(4))
    result=select(c/f16(2),c+f16(.5),False)
    output[0]=result.x
    output[1]=result.y
    output[2]=result.z
    output[3]=result.w
"#,
    );
    assert!(p.source().contains("vec2<f16>"));
    assert!(p.source().contains("vec3<f16>"));
    assert!(p.source().contains("vec4<f16>"));
    specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
}
#[test]
fn half_struct_tail_offsets_runtime_stride_and_uniform_use_the_same_layout_owner() {
    let p = compile(
        r#"enable("f16")
class Pair:
    vector:vec3h
    tail:f16
class Uniforms:
    a:vec4h
    b:vec4h
pair:Pair=storage(group=0,binding=0,access="read_write")
runtime:array[f16]=storage(group=0,binding=1,access="read")
uniforms:Uniforms=uniform(group=0,binding=2)
@compute(workgroup_size=(1,1,1))
def main()->None:
    pair.tail=runtime[0]+uniforms.a.x
"#,
    );
    let resources = &p.reflection().resources;
    let sizes: Vec<_> = resources
        .iter()
        .map(|r| {
            let ShaderModuleResourceKind::Buffer { layout, .. } = &r.kind else {
                panic!("buffer")
            };
            (layout.minimum_size, layout.runtime_array_stride)
        })
        .collect();
    assert_eq!(
        sizes,
        [(Some(8), None), (Some(2), Some(2)), (Some(16), None)]
    );
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let ir = stage.naga29_module();
    let (_, pair) = ir
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("Pair"))
        .unwrap();
    let naga::TypeInner::Struct { members, span } = &pair.inner else {
        panic!("Pair")
    };
    assert_eq!(*span, 8);
    assert_eq!(members.iter().map(|m| m.offset).collect::<Vec<_>>(), [0, 6]);
}
#[test]
fn half_enable_target_and_half_in_float_target_are_independent_gates() {
    assert!(compile_python_module(KERNEL, "half.xsl", &Default::default()).is_err());
    let options = ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(
            naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32.bits(),
        )
        .unwrap(),
        ..Default::default()
    };
    assert!(compile_python_module(KERNEL, "half.xsl", &options).is_err());
    reject(KERNEL.strip_prefix("enable(\"f16\")\n").unwrap());
}
#[test]
fn malformed_late_duplicate_and_runtime_enable_preserve_utf8_author_locations() {
    let e = reject(
        "# 中文注释\n\nenable(\"unknown\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    pass\n",
    );
    assert_eq!(e.filename, "半精度/作者.xsl");
    assert_eq!(e.line, 3);
    assert_eq!(e.column, 1);
    for prefix in [
        "value=1\nenable(\"f16\")\n",
        "enable(\"f16\")\nenable(\"f16\")\n",
        "enable(1)\n",
    ] {
        reject(&format!(
            "{prefix}@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    pass\n"
        ));
    }
    reject("@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    enable(\"f16\")\n");
}
#[test]
fn unsupported_half_overloads_and_mixed_concrete_arithmetic_reject_without_float_widening() {
    for expression in [
        "f16(1)+1.0",
        "f16(1)+1",
        "ldexp(f16(.5),u32(1))",
        "quantizeToF16(f16(.5))",
        "pack2x16float(vec2h(f16(.5)))",
        "min(vec2h(f16(.5)),f16(1))",
        "fma(f16(.5),f16(.5),1.0)",
        "refract(vec2h(f16(.5)),vec2h(f16(.5)),1.0)",
        "refract(vec2h(f16(.5)),vec2(1.0),f16(1))",
        "bitcast[u32](f16(.5))",
        "f16(1)**f16(2)",
    ] {
        reject(&format!(
            "enable(\"f16\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value={expression}\n"
        ));
    }
    reject(
        "enable(\"f16\")\nvalue=f16(70000.0)\noutput:array[f16]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=value\n",
    );
    assert!(
        crate::compile_xsl(
            "def material():\n    value=f16(.5)\n    return surface(roughness=value)\n",
            "surface.xsl"
        )
        .is_err()
    );
}
#[test]
fn half_override_default_is_real_but_public_float_override_cannot_impersonate_half() {
    let p = compile(
        "enable(\"f16\")\namount:f16=override(f16(.5),id=7)\noutput:array[f32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=f32(amount)\n",
    );
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    assert_eq!(stage.target(), options().target);
    let value = ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::F32(0.5),
    };
    assert!(specialize_shader_stage(&p, "main", &[value], Default::default()).is_err());
}
