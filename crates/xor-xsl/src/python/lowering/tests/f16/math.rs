//! 同型数学的作者类型、共同阶段和匿名结果 ABI。
use super::*;
mod creation_decomposition;
mod decomposition;

#[test]
fn half_componentwise_math_retains_scalar_and_vector_precision() {
    for (constructor, result) in [
        ("f16", "f16"),
        ("vec2h", "vec2<f16>"),
        ("vec3h", "vec3<f16>"),
        ("vec4h", "vec4<f16>"),
    ] {
        let symbols = [
            (
                1,
                &[
                    "abs",
                    "sign",
                    "floor",
                    "ceil",
                    "round",
                    "trunc",
                    "fract",
                    "sin",
                    "cos",
                    "tan",
                    "asin",
                    "acos",
                    "atan",
                    "sqrt",
                    "inverseSqrt",
                    "exp",
                    "exp2",
                    "log",
                    "log2",
                    "degrees",
                    "radians",
                    "cosh",
                    "sinh",
                    "tanh",
                    "acosh",
                    "asinh",
                    "atanh",
                ][..],
            ),
            (2, &["min", "max", "pow", "step", "atan2"][..]),
            (3, &["mix", "clamp", "fma"][..]),
        ];
        let mut source = format!(
            r#"enable("f16")
input:array[f16]=storage(group=0,binding=0,access="read")
output:array[{constructor}]=storage(group=0,binding=1,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    x={constructor}(input[0])
"#
        );
        let mut index = 0;
        for (arity, names) in symbols {
            let args = std::iter::repeat_n("x", arity)
                .collect::<Vec<_>>()
                .join(",");
            for name in names {
                source.push_str(&format!("    output[{index}]={name}({args})\n"));
                index += 1;
            }
        }
        let program = compile(&source);
        assert!(program.source().contains(&format!("array<{result}>")));
        for (_, names) in symbols {
            for name in names {
                assert!(program.source().contains(&format!("{name}(")));
            }
        }
        specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    }
}

#[test]
fn half_anonymous_decomposition_and_mixed_exponents_keep_typed_members() {
    let program = compile(
        r#"enable("f16")
input:array[f16]=storage(group=0,binding=0,access="read")
half_out:array[f16]=storage(group=0,binding=1,access="read_write")
int_out:array[i32]=storage(group=0,binding=2,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    scalar_part=modf(input[0])
    vec_part=modf(vec2h(input[0],input[1]))
    scalar_exp=frexp(input[0])
    vec_exp=frexp(vec2h(input[0],input[1]))
    half_out[0]=scalar_part.fract
    half_out[1]=vec_part.whole.y
    half_out[2]=ldexp(scalar_exp.fract,scalar_exp.exp)
    half_out[3]=ldexp(vec_exp.fract,vec_exp.exp).y
    int_out[0]=scalar_exp.exp
    int_out[1]=vec_exp.exp.y
"#,
    );
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let specials = &stage.naga29_module().special_types.predeclared_types;
    for size in [None, Some(naga::VectorSize::Bi)] {
        for kind in [
            naga::PredeclaredType::ModfResult {
                size,
                scalar: naga::Scalar::F16,
            },
            naga::PredeclaredType::FrexpResult {
                size,
                scalar: naga::Scalar::F16,
            },
        ] {
            assert!(specials.contains_key(&kind), "{kind:?}");
        }
    }
    for expression in [
        "modf(input[0]).whole",
        "frexp(input[0]).fract",
        "modf(vec2h(input[0])).whole.y",
    ] {
        let source = format!(
            r#"enable("f16")
input:array[f16]=storage(group=0,binding=0,access="read")
output:array[f32]=storage(group=0,binding=1,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]={expression}
"#
        );
        reject(&source);
    }
}

#[test]
fn half_modf_and_frexp_are_represented_in_native_ir_alongside_f32() {
    let p = compile(include_str!("math.xsl"));
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let specials = &stage.naga29_module().special_types.predeclared_types;
    for scalar in [naga::Scalar::F16, naga::Scalar::F32] {
        for size in [None, Some(naga::VectorSize::Bi)] {
            assert!(specials.contains_key(&naga::PredeclaredType::ModfResult { size, scalar }));
            assert!(specials.contains_key(&naga::PredeclaredType::FrexpResult { size, scalar }));
        }
    }
}

#[test]
fn half_product_math_fixture_keeps_half_and_f32_buffers_in_the_same_module() {
    let python = compile(include_str!("math.xsl"));
    let native =
        compile_shader_module(include_str!("math.wgsl"), "半精度/验收.wgsl", &options()).unwrap();
    for program in [python.as_ref(), native.as_ref()] {
        specialize_shader_stage(program, "main", &[], Default::default()).unwrap();
        let layouts = program
            .reflection()
            .resources
            .iter()
            .map(|resource| {
                let ShaderModuleResourceKind::Buffer { layout, .. } = &resource.kind else {
                    panic!("buffer")
                };
                layout.minimum_size
            })
            .collect::<Vec<_>>();
        assert_eq!(layouts, [Some(8), Some(44), Some(24)]);
    }
}

#[test]
fn half_geometry_matches_vector_signatures_and_scalar_eta() {
    let source = r#"enable("f16")
input:array[f16]=storage(group=0,binding=0,access="read")
output:array[f16]=storage(group=0,binding=1,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    v=vec3h(input[0],input[1],input[2])
    w=vec3h(input[3],input[4],input[5])
    output[0]=dot(v,w)
    output[1]=length(v)
    output[2]=cross(v,w).x
    output[3]=normalize(v).x
    output[4]=mix(v,w,input[0]).x
    output[5]=faceForward(v,w,v).x
    output[6]=reflect(v,w).x
    output[7]=refract(v,w,input[0]).x
"#;
    let p = compile(source);
    specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let fragment = r#"enable("f16")
@fragment()
def fs(p:builtin[vec4,"position"])->location[vec4,0]:
    return vec4(f32(dpdx(f16(p.x))))
"#;
    assert!(reject(fragment).message.contains("导数函数需要"));
}

#[test]
fn half_supported_const_and_override_math_stays_in_the_shared_evaluator() {
    let program = compile(
        r#"enable("f16")
base=f16(2.5)
const_half=clamp(abs(-base),f16(1),f16(2))
item:f16=override(fma(const_half,f16(0.5),f16(0.25)))
output:array[f16]=storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=item
"#,
    );
    assert!(program.source().contains("override item: f16 = fma(clamp("));
    specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
}
