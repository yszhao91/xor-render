//! 同内核反射验证真实buffer权限/布局与入口；不将source字符串断言当GPU证明。
use super::*;
use crate::shader_module::{ShaderBufferAddressSpace, ShaderModuleResourceKind, ShaderModuleStage};
#[test]
fn python_native_module_retains_real_compute_resources_override_and_barrier() {
    let module = compile(KERNEL);
    let reflection = module.reflection();
    assert_eq!(reflection.entries.len(), 1);
    let entry = &reflection.entries[0];
    assert_eq!(entry.name, "reverse_words");
    assert_eq!(entry.stage, ShaderModuleStage::Compute);
    assert_eq!(entry.workgroup_size, [8, 1, 1]);
    assert_eq!(entry.resources.len(), 3);
    assert_eq!(reflection.resources.len(), 3);
    for binding in 0..3 {
        let resource = reflection
            .resources
            .iter()
            .find(|r| r.group == 0 && r.binding == binding)
            .unwrap();
        let ShaderModuleResourceKind::Buffer {
            address_space,
            layout,
        } = &resource.kind
        else {
            panic!("必须是真实buffer")
        };
        if binding == 0 {
            assert_eq!(*address_space, ShaderBufferAddressSpace::Uniform);
            assert_eq!(layout.minimum_size, Some(16));
        } else {
            assert_eq!(
                *address_space,
                ShaderBufferAddressSpace::Storage {
                    read: true,
                    write: binding == 2,
                }
            );
            assert_eq!(layout.runtime_array_stride, Some(4));
        }
    }
    assert_eq!(reflection.overrides.len(), 1);
    assert_eq!(reflection.overrides[0].id, Some(7));
    assert_eq!(reflection.overrides[0].name.as_deref(), Some("GAIN"));
    assert!(reflection.overrides[0].has_default);
    assert!(module.source().contains("workgroupBarrier();"));
    assert!(!module.source().contains("XorSurfaceInput"));
    assert!(!module.source().contains("XorMaterialParameters"));
}
#[test]
fn module_helpers_multiple_entries_and_runtime_array_query_use_the_same_compiler() {
    compile(
        r#"from xsl import u32, array, storage, compute
data: array[u32] = storage(group=0,binding=0,access="read_write")
def helper(v: u32) -> u32:
    return v + u32(1)
@compute(workgroup_size=(1,1,1))
def first() -> None:
    data[0] = helper(array_length(data))
@compute(workgroup_size=(1,1,1))
def second() -> None:
    data[0] = helper(u32(8))
"#,
    );
}
#[test]
fn storage_tail_runtime_array_is_an_address_space_reference_without_value_copy() {
    compile(
        r#"from xsl import u32, array, storage, compute
class Values:
    count: u32
    values: array[u32]
data: Values = storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main() -> None:
    data.values[0] = array_length(data.values)
"#,
    );
}
#[test]
fn module_resource_fixed_array_length_does_not_inherit_surface_4096_limit() {
    let lowered = crate::python::lower_shader_module(
        r#"from xsl import array, u32, storage, compute
data: array[u32,5000] = storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main() -> None:
    data[0] = u32(1)
"#,
        "large-array.xsl",
    )
    .unwrap();
    assert!(lowered.wgsl.contains("array<u32, 5000>"));
}
