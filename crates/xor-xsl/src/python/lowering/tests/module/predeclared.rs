//! 真实预定义类型/Store/CAS效果回归；数值GPU门另沿原Host运行，不用字符串猜执行成功。
mod rejection;
use super::*;
use crate::shader_module::specialize_shader_stage;

const PARTS: &str = include_str!("predeclared/parts.xsl");
const ATOMIC: &str = include_str!("predeclared/atomic.xsl");

#[test]
fn inferred_var_copy_and_arrays_retain_actual_naga_predeclared_types() {
    let program = compile(PARTS);
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let module = stage.naga29_module();
    let result_types = module
        .special_types
        .predeclared_types
        .values()
        .copied()
        .collect::<Vec<_>>();
    assert!(result_types.len() >= 2);
    assert!(
        module.entry_points[0]
            .function
            .local_variables
            .iter()
            .any(|(_, v)| result_types.contains(&v.ty))
    );
    assert!(module.entry_points[0].function.local_variables.iter().any(|(_, v)| matches!(module.types[v.ty].inner, naga::TypeInner::Array { base, .. } if result_types.contains(&base))));
    assert!(
        !program.source().contains("__modf_result") && !program.source().contains("__frexp_result")
    );
}

#[test]
fn every_f32_scalar_vector_shape_can_modify_fields_and_return_projections_from_helpers() {
    for (ty, vector) in [
        ("f32", false),
        ("vec2", true),
        ("vec3", true),
        ("vec4", true),
    ] {
        let value = if vector {
            format!("{ty}(source[0])")
        } else {
            "source[0]".into()
        };
        let component = if vector { ".x" } else { "" };
        let source = format!(
            "source:array[f32]=storage(group=0,binding=0,access=\"read\")\noutput:array[f32]=storage(group=0,binding=1,access=\"read_write\")\ndef helper(value:{ty})->{ty}:\n    fraction=modf(value)\n    fraction.fract=fraction.fract*2.0\n    exponent=frexp(value)\n    exponent.fract=exponent.fract+fraction.fract\n    return exponent.fract\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=helper({value}){component}\n"
        );
        compile(&source);
    }
}

#[test]
fn cas_mutable_result_copy_and_arrays_keep_single_actual_atomic_effect_per_call() {
    let program = compile(ATOMIC);
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let mut compares = 0;
    crate::shader_module::control_flow::visit(
        &stage.naga29_module().entry_points[0].function.body,
        |statement| {
            if matches!(
                statement,
                naga::Statement::Atomic {
                    fun: naga::AtomicFunction::Exchange { compare: Some(_) },
                    ..
                }
            ) {
                compares += 1;
            }
        },
    );
    assert_eq!(compares, 2, "推导匿名类型不能额外执行CAS");
    assert!(stage.reflection().entries[0].resources[0].atomic);
}

#[test]
fn already_initialized_anonymous_values_can_be_updated_inside_dynamic_if_and_loop() {
    compile(
        "source:array[f32]=storage(group=0,binding=0,access=\"read\")\noutput:array[f32]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value=modf(source[0])\n    if source[0]>0.0:\n        value=modf(source[0]+1.0)\n    else:\n        value.whole=2.0\n    for i in range(2):\n        value.fract+=0.25\n    output[0]=value.fract+value.whole\n",
    );
}
