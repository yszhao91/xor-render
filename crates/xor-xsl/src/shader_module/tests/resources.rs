use super::*;

#[test]
fn each_entry_uses_its_real_helper_and_pointer_closure_without_dead_helpers() {
    let program = compile(fixtures::MULTI);
    let reflection = program.reflection();
    assert_eq!(reflection.resources.len(), 4);
    let first = &reflection.entries[0];
    let second = &reflection.entries[1];
    assert_eq!(first.name, "first");
    assert_eq!(second.name, "second");
    assert_eq!(
        first
            .resources
            .iter()
            .map(|u| u.resource_index)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert!(first.resources[0].write);
    assert!(first.resources[1].read);
    assert_eq!(
        second
            .resources
            .iter()
            .map(|u| u.resource_index)
            .collect::<Vec<_>>(),
        vec![2]
    );
    assert!(second.resources[0].write);
    assert!(program.source().contains("dead_helper"));
}

#[test]
fn declaration_permissions_and_buffer_minimum_layout_remain_separate_from_usage() {
    let program = compile(fixtures::COMPUTE);
    let resources = &program.reflection().resources;
    assert_eq!((resources[0].group, resources[0].binding), (0, 0));
    assert_eq!(
        resources[0].kind,
        ShaderModuleResourceKind::Buffer {
            address_space: ShaderBufferAddressSpace::Uniform,
            layout: ShaderBufferLayout {
                minimum_size: Some(16),
                runtime_array_stride: None
            },
        }
    );
    for resource in &resources[1..] {
        let ShaderModuleResourceKind::Buffer { layout, .. } = &resource.kind else {
            panic!("真实Storage必须反射为Buffer")
        };
        assert_eq!(layout.minimum_size, Some(4));
        assert_eq!(layout.runtime_array_stride, Some(4));
    }
    let source = "@group(0) @binding(0) var<storage,read_write> data:array<u32>; @compute @workgroup_size(1) fn main() { let value=data[0]; }";
    let program = compile(source);
    let ShaderModuleResourceKind::Buffer { address_space, .. } =
        program.reflection().resources[0].kind
    else {
        panic!("Storage类型")
    };
    assert!(matches!(
        address_space,
        ShaderBufferAddressSpace::Storage {
            read: true,
            write: true,
        }
    ));
    let usage = program.reflection().entries[0].resources[0];
    assert!(usage.read && !usage.write);
}

#[test]
fn struct_tail_runtime_array_keeps_author_alignment_size_and_true_minimum_bytes() {
    let source = r#"
struct Values {
    header:vec3<f32>,
    @align(16) @size(32) marker:u32,
    tail:array<vec3<f32>>,
}
@group(0) @binding(0) var<storage,read_write> data:Values;
@compute @workgroup_size(1) fn main() { data.marker=arrayLength(&data.tail); }
"#;
    let program = compile(source);
    let ShaderModuleResourceKind::Buffer { layout, .. } = program.reflection().resources[0].kind
    else {
        panic!("真实Buffer")
    };
    // header16对齐，marker从16起占32字节，tail从48起至少一个stride16元素。
    assert_eq!(layout.minimum_size, Some(64));
    assert_eq!(layout.runtime_array_stride, Some(16));
}

#[test]
fn query_usage_and_storage_atomic_usage_keep_their_distinct_flags() {
    let source = r#"
@group(0) @binding(0) var<storage,read_write> data:array<atomic<u32>>;
@group(0) @binding(1) var<storage,read_write> result:array<u32>;
@compute @workgroup_size(1) fn main() {
    let count=arrayLength(&data);
    result[0]=atomicAdd(&data[0],count);
}
"#;
    let program = compile(source);
    let usage = program.reflection().entries[0].resources[0];
    assert!(usage.query && usage.atomic);
}

#[test]
fn storage_pointer_parameters_are_an_explicit_backend_language_extension_gap() {
    let source = "@group(0) @binding(0) var<storage,read_write> data:atomic<u32>; fn add(p:ptr<storage,atomic<u32>,read_write>) {let value=atomicAdd(p,1u);} @compute @workgroup_size(1) fn main(){add(&data);}";
    let error =
        compile_shader_module(source, "unsupported-pointer.wgsl", &Default::default()).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
    assert!(
        error.message.contains("Storage") && error.message.contains("passed into functions"),
        "{error}"
    );
}

#[test]
fn legal_global_helpers_keep_per_entry_atomic_effects_and_ignore_dead_helpers() {
    let source = r#"
struct Values { plain:u32, counter:atomic<u32> }
@group(0) @binding(0) var<storage,read_write> left:Values;
@group(0) @binding(1) var<storage,read_write> right:Values;
fn left_add(){let old=atomicAdd(&left.counter,1u);}
fn right_add(){let old=atomicAdd(&right.counter,1u);}
fn dead(){right_add();}
@compute @workgroup_size(1) fn first(){left_add();}
@compute @workgroup_size(1) fn second(){right_add();}
@compute @workgroup_size(1) fn ordinary(){left.plain=3u;}
"#;
    let program = compile(source);
    let entries = &program.reflection().entries;
    assert_eq!(entries[0].resources.len(), 1);
    assert_eq!(entries[0].resources[0].resource_index, 0);
    assert!(entries[0].resources[0].atomic);
    assert_eq!(entries[1].resources.len(), 1);
    assert_eq!(entries[1].resources[0].resource_index, 1);
    assert!(entries[1].resources[0].atomic);
    assert!(!entries[2].resources[0].atomic);
}

#[test]
fn atomic_load_and_store_are_detected_from_real_pointer_target_types() {
    let source = r#"
struct Values { plain:u32, counter:atomic<u32> }
@group(0) @binding(0) var<storage,read_write> data:Values;
@compute @workgroup_size(1) fn load() { let value=atomicLoad(&data.counter); }
@compute @workgroup_size(1) fn store() { atomicStore(&data.counter,3u); }
@compute @workgroup_size(1) fn ordinary() { data.plain=data.plain+1u; }
"#;
    let program = compile(source);
    let entries = &program.reflection().entries;
    assert!(entries[0].resources[0].atomic);
    assert!(entries[1].resources[0].atomic);
    assert!(!entries[2].resources[0].atomic);
}

#[test]
fn native_2d_integer_and_3d_resource_shapes_are_not_limited_to_pbr_slots() {
    let source = r#"
@group(2) @binding(9) var volume:texture_3d<f32>;
@group(2) @binding(10) var labels:texture_2d<u32>;
@group(2) @binding(11) var filtering:sampler;
@group(2) @binding(12) var destination:texture_storage_2d<rgba8unorm,write>;
@compute @workgroup_size(1) fn main() {
    let sample=textureSampleLevel(volume,filtering,vec3<f32>(0.5),0.0);
    let label=textureLoad(labels,vec2<i32>(0),0).x;
    textureStore(destination,vec2<i32>(0),sample+vec4<f32>(f32(label)));
}
"#;
    let program = compile(source);
    assert_eq!(program.reflection().entries[0].resources.len(), 4);
    assert!(matches!(
        program.reflection().resources[0].kind,
        ShaderModuleResourceKind::Texture {
            dimension: ShaderTextureDimension::D3,
            ..
        }
    ));
    assert!(matches!(
        program.reflection().resources[1].kind,
        ShaderModuleResourceKind::Texture {
            class: ShaderTextureClass::Sampled {
                kind: ShaderScalarKind::Uint,
                ..
            },
            ..
        }
    ));
}
