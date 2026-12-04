//! 调用所有权与特化边界仍沿同一前端/Common Core，不把新builtin变成宿主求值。
use super::cpu::compile;
use crate::shader_module::*;
#[test]
fn bit_calls_keep_once_only_order_and_user_function_precedence() {
    let p = compile(
        r#"counter:u32=private(u32(0))
output:array[u32]=storage(group=0,binding=0,access="read_write")
def bump()->u32:
    global counter
    counter+=u32(1)
    return counter
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=insertBits(bump(),bump(),0,1)
"#,
    );
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let mut calls = 0;
    crate::shader_module::control_flow::visit(
        &stage.naga29_module().entry_points[0].function.body,
        |s| {
            calls += usize::from(matches!(s, naga::Statement::Call { .. }));
        },
    );
    assert_eq!(
        calls, 2,
        "两个实参各真实调用一次；数值次序另由产品GPU门证明"
    );
    let p = compile(
        r#"output:array[u32]=storage(group=0,binding=0,access="read_write")
def countOneBits(v:u32)->u32:
    return v+u32(7)
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=countOneBits(u32(1))
"#,
    );
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    for function in stage
        .naga29_module()
        .functions
        .iter()
        .map(|(_, f)| f)
        .chain(
            stage
                .naga29_module()
                .entry_points
                .iter()
                .map(|e| &e.function),
        )
    {
        assert!(!function.expressions.iter().any(|(_, e)| matches!(
            e,
            naga::Expression::Math {
                fun: naga::MathFunction::CountOneBits,
                ..
            }
        )));
    }
}
#[test]
fn bit_override_range_is_validated_by_common_specializer() {
    let p = compile(
        r#"OFFSET:u32=override(u32(0),id=1)
COUNT:u32=override(u32(1),id=2)
output:array[u32]=storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=extractBits(u32(4294967295),OFFSET,COUNT)
"#,
    );
    let values = [(1, 31), (2, 2)].map(|(id, n)| ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(id),
        value: ShaderModuleScalarValue::U32(n),
    });
    assert!(
        specialize_shader_stage(&p, "main", &values, Default::default()).is_err(),
        "override区间越界不能按动态clamp冒合法"
    );
}
