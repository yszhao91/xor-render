use super::*;

#[test]
fn nested_comments_unicode_members_aliases_and_constant_math_keep_exact_layout() {
    let source = "const A:u32=16u;const B=min(A,32u)-1u;alias Flag=bool;\n\
        struct S{@align((A/*外/*内*/注*/)) 甲:Flag,@size(B) 乙:Flag}\n\
        var<workgroup> value:array<S,3>;@compute @workgroup_size(1)fn main(){value[0].甲=true;}";
    let program = compile(source);
    assert_eq!(
        program.reflection().entries[0].workgroup_storage_bytes,
        Some(96)
    );
    let work = program.layout_work();
    assert_eq!(work.probes, 2);
    assert!(work.source_bytes > source.len());
    assert!(work.source_capacity >= work.source_bytes);
    assert!(work.ir_items > program.reflection().ir_items);
    assert!(work.token_capacity_bytes > 0 && work.metadata_capacity_bytes > 0);
}

#[test]
fn legal_author_source_at_existing_limit_does_not_limit_auxiliary_source() {
    let base = "struct S{@align(16)x:f32} @compute @workgroup_size(1)fn main(){}";
    let options = ShaderModuleOptions::default();
    let source = format!(
        "{base}{}",
        " ".repeat(options.limits.max_source_bytes - base.len())
    );
    let program = compile_shader_module(&source, "边界.wgsl", &options).unwrap();
    assert!(program.layout_work().source_bytes > options.limits.max_source_bytes);
    assert_eq!(program.source(), source);
    let options = ShaderModuleOptions {
        limits: ShaderModuleLimits {
            max_source_bytes: source.len() - 1,
            ..options.limits
        },
        ..options
    };
    assert_eq!(
        compile_shader_module(&source, "边界.wgsl", &options)
            .unwrap_err()
            .kind,
        ShaderModuleDiagnosticKind::Budget
    );
}

#[test]
fn resolved_alias_global_names_cannot_collide_with_auxiliary_consts() {
    let source = "alias xor_layout_probe_0=u32;alias xor_layout_probe_1=xor_layout_probe_0;\n\
        const xor_layout_probe_2=16u;fn xor_layout_probe_3()->u32{return 2u;}\n\
        struct S{@align(xor_layout_probe_2)x:f32}var<workgroup> value:S;\n\
        @compute @workgroup_size(1)fn main(){value.x=f32(xor_layout_probe_3());}";
    assert_eq!(compile(source).layout_work().probes, 1);
}

#[test]
fn forward_struct_declarations_do_not_require_attribute_ranges_to_follow_type_arena_order() {
    let source = "struct Outer{x:f32,inner:Inner}struct Inner{@align(32)x:f32,y:f32}\n\
        var<workgroup> value:array<Outer,2>;@compute @workgroup_size(1)fn main(){value[0].inner.y=1.;}";
    assert_eq!(
        compile(source).reflection().entries[0].workgroup_storage_bytes,
        Some(128)
    );
}

#[test]
fn boolean_attribute_size_and_alignment_use_validation_class_not_backend_unsupported() {
    for attr in ["@size(1)", "@align(1)"] {
        let source = format!(
            "struct S{{{attr}x:bool}}var<workgroup> value:S;@compute @workgroup_size(1)fn main(){{value.x=true;}}"
        );
        let error = compile_shader_module(&source, "属性.wgsl", &Default::default()).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
    }
}
