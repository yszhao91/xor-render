//! 导出能力不足是Unsupported；同一合法Stage可直达Native IR，不能静默改变字节布局。
use super::*;

#[test]
fn sized_member_and_recursive_same_span_offset_changes_are_explicitly_unsupported() {
    let cases = [
        (
            "struct P{@size(16) a:f32,b:f32}",
            "@group(0) @binding(0) var<storage,read_write> value:P;",
            "value.b=7.0;",
        ),
        (
            "struct P{@size(8) a:f32,b:f32,c:vec4f}",
            "@group(0) @binding(0) var<storage,read_write> value:P;",
            "value.b=7.0;",
        ),
        (
            "struct P{@size(8) a:f32,b:f32,c:vec4f}",
            "@group(0) @binding(0) var<storage,read_write> value:array<P,2>;",
            "value[1].b=7.0;",
        ),
        (
            "struct P{@size(8) a:f32,b:f32,c:vec4f}",
            "@group(0) @binding(0) var<storage,read_write> value:array<P>;",
            "value[0].b=7.0;",
        ),
        (
            "struct P{@size(8) a:f32,b:f32,c:vec4f} struct Outer{cells:array<P,2>}",
            "@group(0) @binding(0) var<storage,read_write> value:Outer;",
            "value.cells[1].b=7.0;",
        ),
        (
            "struct P{@size(8) a:f32,b:f32,c:vec4f}",
            "var<workgroup> value:P;",
            "value.b=7.0;",
        ),
        (
            "struct P{@size(8) a:f32,b:f32,c:vec4f}",
            "var<private> value:P;",
            "value.b=7.0;",
        ),
        (
            "struct P{@size(16) a:f32}",
            "@group(0) @binding(0) var<storage,read_write> value:array<P,2>;",
            "value[1].a=7.0;",
        ),
    ];
    for (types, global, body) in cases {
        let source = format!("{types} {global} @compute @workgroup_size(1) fn main(){{{body}}}");
        let original = compile(&source);
        let stage = specialize_shader_stage(&original, "main", &[], Default::default()).unwrap();
        assert_eq!(stage.entry(), "main");
        let error = stage.into_wgsl().unwrap_err();
        assert_eq!(
            error.kind,
            ShaderModuleDiagnosticKind::Unsupported,
            "{error}\n{source}"
        );
        assert!(error.message.contains("布局"), "{error}");
    }
}

#[test]
fn same_span_negative_really_changes_member_offset_not_only_minimum_size() {
    let original = compile(
        "struct P{@size(8)a:f32,b:f32,c:vec4f} @group(0) @binding(0) var<storage,read_write> value:P; @compute @workgroup_size(1) fn main(){value.b=7.0;}",
    );
    let stage = specialize_shader_stage(&original, "main", &[], Default::default()).unwrap();
    let global = stage
        .naga29_module()
        .global_variables
        .iter()
        .next()
        .unwrap()
        .1;
    let naga::TypeInner::Struct { members, span } = &stage.naga29_module().types[global.ty].inner
    else {
        panic!("应保真实struct");
    };
    assert_eq!(*span, 32);
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 8, 16]
    );
    let error = stage.into_wgsl().unwrap_err();
    assert!(
        error.message.contains("偏移"),
        "同span不能漏掉成员漂移：{error}"
    );
}

#[test]
fn ordinary_nested_shared_types_arrays_matrix_and_atomic_keep_one_export_identity() {
    let original = compile(
        r#"
struct Leaf{v:vec3f,t:f32}
struct Branch{first:Leaf,second:Leaf}
struct Root{cells:array<Branch,2>,matrix:mat3x2f,counter:atomic<u32>}
@group(0) @binding(0) var<storage,read_write> value:Root;
@compute @workgroup_size(1) fn main(){value.cells[1].first.v=vec3f(1.0);value.matrix[0][0]=2.0;atomicStore(&value.counter,1u);}
"#,
    );
    let stage = specialize_shader_stage(&original, "main", &[], Default::default()).unwrap();
    let digest = stage.digest();
    let exported = stage.into_wgsl().unwrap();
    assert_eq!(exported.digest(), digest);
    assert!(exported.reflection().entries[0].resources[0].atomic);
}

#[test]
fn nonbinding_global_order_and_writer_renaming_do_not_reject_ordinary_exports() {
    let original = compile(
        r#"
fn main7()->u32{later=earlier+1u;return later;}
var<private> earlier:u32;
var<private> later:u32;
var<workgroup> shared_values:array<u32,2>;
@group(0) @binding(0) var<storage,read_write> outputs:array<u32>;
@compute @workgroup_size(1) fn main7_(){earlier=3u;shared_values[0]=main7();outputs[0]=shared_values[0];}
"#,
    );
    let stage = specialize_shader_stage(&original, "main7_", &[], Default::default()).unwrap();
    assert_eq!(
        stage.into_wgsl().unwrap().reflection().entries[0].name,
        "main7_"
    );
}

#[test]
fn atomic_and_scalar_types_are_not_equated_when_their_byte_sizes_match() {
    let atomic = compile(
        "@group(0) @binding(0) var<storage,read_write> value:atomic<u32>; @compute @workgroup_size(1) fn main(){atomicStore(&value,1u);}",
    );
    let scalar = compile(
        "@group(0) @binding(0) var<storage,read_write> value:u32; @compute @workgroup_size(1) fn main(){value=1u;}",
    );
    assert!(
        crate::shader_module::specialization::layout_equivalence::check(
            &atomic._module,
            &scalar._module
        )
        .is_err()
    );
}
