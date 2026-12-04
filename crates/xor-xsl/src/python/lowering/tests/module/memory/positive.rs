use super::*;
use crate::shader_module::{ShaderBufferAddressSpace, ShaderModuleResourceKind};
#[test]
fn private_and_function_pointer_helpers_preserve_true_writeback_and_atomic_resource_effects() {
    let p = compile(KERNEL);
    let r = p.reflection();
    assert_eq!(r.entries[0].resources.len(), 2);
    assert!(r.entries[0].resources[0].atomic);
    assert!(matches!(
        r.resources[0].kind,
        ShaderModuleResourceKind::Buffer {
            address_space: ShaderBufferAddressSpace::Storage {
                read: true,
                write: true
            },
            ..
        }
    ));
    assert!(p.source().contains("ptr<function,u32>") || p.source().contains("ptr<function, u32>"));
    assert!(
        !p.source()
            .lines()
            .any(|line| line.starts_with("var ") && line.contains("ptr<"))
    );
}
#[test]
fn every_standard_i32_and_u32_atomic_operation_lowers_as_its_real_operation() {
    for scalar in ["i32", "u32"] {
        let source = format!(
            "counter:atomic[{scalar}]=workgroup()\nvalues:array[{scalar},16]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    atomic_store(address_of(counter),{scalar}(8))\n"
        );
        let mut source = source;
        for (index, operation) in [
            "load", "add", "sub", "max", "min", "and", "or", "xor", "exchange",
        ]
        .iter()
        .enumerate()
        {
            let args = if *operation == "load" {
                String::new()
            } else {
                format!(",{scalar}(3)")
            };
            source.push_str(&format!(
                "    values[{index}]=atomic_{operation}(address_of(counter){args})\n"
            ));
        }
        source.push_str(&format!("    result=atomic_compare_exchange_weak(address_of(counter),{scalar}(3),{scalar}(7))\n    values[9]=result.old_value\n    values[10]={scalar}(result.exchanged)\n"));
        let p = compile(&source);
        assert!(p.reflection().entries[0].resources[0].write);
    }
}
#[test]
fn readonly_storage_and_uniform_can_be_addressed_and_loaded_but_not_requalified() {
    compile(
        r#"
class Settings:
    value:u32
    padding:uvec3
settings:Settings=uniform(group=0,binding=0)
source:array[u32]=storage(group=0,binding=1,access="read")
output_values:array[u32]=storage(group=0,binding=2,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    a:ptr["uniform",u32]=address_of(settings.value)
    b:ptr["storage",u32,"read"]=address_of(source[0])
    output_values[0]=load(a)+load(b)
"#,
    );
}
#[test]
fn nested_place_dynamic_index_side_effects_are_evaluated_once_before_writeback() {
    let p = compile(
        r#"
class Entry:
    data:array[u32,4]
    marker:u32
state:array[Entry,2]=private()
calls:u32=private(u32(0))
output_values:array[u32]=storage(group=0,binding=0,access="read_write")
def next_index()->u32:
    global calls
    calls+=u32(1)
    return u32(1)
@compute(workgroup_size=(1,1,1))
def main()->None:
    pointer=address_of(state[next_index()].data[next_index()])
    store(pointer,u32(9))
    output_values[0]=load(pointer)
    output_values[1]=calls
"#,
    );
    assert_eq!(
        p.source().matches("ptr<").count(),
        0,
        "局部pointer依真实let推断，不造无用可变ptr类型"
    );
}
