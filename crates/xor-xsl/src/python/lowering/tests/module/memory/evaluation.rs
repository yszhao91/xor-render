//! 编译合同只验入口；真正求值次序由同一输入的GPU读回与独立数值oracle验收。
use super::*;
const SOURCE: &str = include_str!("evaluation.xsl");
#[test]
fn left_to_right_values_keywords_augassign_and_short_circuit_compile_in_one_real_module() {
    let p = compile(SOURCE);
    assert_eq!(p.reflection().entries.len(), 1);
    assert_eq!(p.reflection().entries[0].resources.len(), 1);
    assert!(p.reflection().entries[0].resources[0].write);
}
#[test]
fn left_value_snapshot_is_really_emitted_before_effectful_call_in_naga_ir() {
    let p = compile(
        "counter:u32=private(u32(1))\ndef bump()->u32:\n    global counter\n    counter+=u32(1)\n    return counter\noutput_values:array[u32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output_values[0]=counter+bump()\n",
    );
    let module = naga::front::wgsl::parse_str(p.source()).unwrap();
    let function = &module.entry_points[0].function;
    let counter = module
        .global_variables
        .iter()
        .find(|(_, v)| v.name.as_deref() == Some("counter"))
        .unwrap()
        .0;
    let mut read_before_call = false;
    for statement in function.body.iter() {
        match statement {
            naga::Statement::Emit(range) => {
                for handle in range.clone() {
                    if let naga::Expression::Load { pointer } = function.expressions[handle]
                        && matches!(function.expressions[pointer],naga::Expression::GlobalVariable(g)if g==counter)
                    {
                        read_before_call = true;
                    }
                }
            }
            naga::Statement::Call { .. } => {
                assert!(read_before_call, "counter必须在bump调用前真实Load");
                return;
            }
            _ => (),
        }
    }
    panic!("未找到必须执行的真实helper调用");
}
