//! 位输入仍走真实特化与原tag5身份；不把f32覆盖或JSON数值当binary16。
use super::*;
fn options() -> ShaderModuleOptions {
    ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(
            naga::valid::Capabilities::SHADER_FLOAT16.bits(),
        )
        .unwrap(),
        ..Default::default()
    }
}
fn program() -> std::sync::Arc<CompiledShaderModule> {
    compile_shader_module("enable f16; @id(7) override amount:f16=0.5h; @group(0) @binding(0) var<storage,read_write> output:array<f16>; @compute @workgroup_size(1) fn main(){output[0]=amount;}","typed-half.wgsl",&options()).unwrap()
}
fn value(selector: ShaderModuleOverrideSelector, bits: u16) -> ShaderModuleOverrideValue {
    ShaderModuleOverrideValue {
        selector,
        value: ShaderModuleScalarValue::F16Bits(bits),
    }
}
fn id(bits: u16) -> ShaderModuleOverrideValue {
    value(ShaderModuleOverrideSelector::Id(7), bits)
}
fn stage(p: &CompiledShaderModule, values: &[ShaderModuleOverrideValue]) -> SpecializedShaderStage {
    specialize_shader_stage(p, "main", values, Default::default()).unwrap()
}
fn stored_bits(stage: &SpecializedShaderStage) -> u16 {
    let ir = stage.naga29_module();
    let function = &ir.entry_points[0].function;
    let mut bits = Vec::new();
    crate::shader_module::control_flow::visit(&function.body, |s| {
        if let naga::Statement::Store { value, .. } = s {
            let literal = match function.expressions[*value] {
                naga::Expression::Literal(literal) => literal,
                naga::Expression::Constant(h) => {
                    crate::shader_module::constant_value::literal(ir, ir.constants[h].init).unwrap()
                }
                ref other => panic!("必须读取原特化后的Literal：{other:?}"),
            };
            let naga::Literal::F16(value) = literal else {
                panic!("真实half Literal")
            };
            bits.push(value.to_bits());
        }
    });
    assert_eq!(bits.len(), 1);
    bits[0]
}
#[test]
fn half_default_name_and_id_equal_values_share_effective_digest() {
    let p = program();
    let default = stage(&p, &[]);
    let by_id = stage(&p, &[id(0x3800)]);
    let by_name = stage(
        &p,
        &[value(
            ShaderModuleOverrideSelector::Name("amount".into()),
            0x3800,
        )],
    );
    assert_eq!(default.digest(), by_id.digest());
    assert_eq!(by_id.digest(), by_name.digest());
    for s in [&default, &by_id, &by_name] {
        assert_eq!(stored_bits(s), 0x3800);
    }
}
#[test]
fn all_finite_half_domains_keep_exact_bits_and_signed_zero_identity() {
    let p = program();
    let bits = [
        0x0000, 0x8000, 0x0001, 0x03ff, 0x0400, 0x3c00, 0xbc00, 0x7bff, 0xfbff,
    ];
    for expected in bits {
        assert_eq!(stored_bits(&stage(&p, &[id(expected)])), expected);
    }
    assert_ne!(
        stage(&p, &[id(0)]).digest(),
        stage(&p, &[id(0x8000)]).digest()
    );
    assert_ne!(
        stage(&p, &[id(0x3800)]).digest(),
        stage(&p, &[id(0x3c00)]).digest()
    );
}
#[test]
fn nonfinite_half_bits_are_rejected_by_the_same_normalization_owner() {
    let p = program();
    for bits in [0x7c00, 0xfc00, 0x7c01, 0xfc01, 0x7e00, 0xfe00] {
        let error =
            specialize_shader_stage(&p, "main", &[id(bits)], Default::default()).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
        assert!(error.message.contains("f16覆盖必须是有限"), "{error}");
    }
}
#[test]
fn half_bits_do_not_coerce_other_declarations_and_float_does_not_coerce_half() {
    for (ty, default, body) in [
        ("f32", "0.5f", "output[0]=amount;"),
        ("i32", "1i", "output[0]=f32(amount);"),
        ("u32", "1u", "output[0]=f32(amount);"),
        (
            "bool",
            "true",
            "if(amount){output[0]=1.0f;}else{output[0]=0.0f;}",
        ),
    ] {
        let source = format!(
            "@id(7) override amount:{ty}={default}; @group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){{{body}}}"
        );
        let p = compile_shader_module(&source, "wrong-type.wgsl", &options()).unwrap();
        let error =
            specialize_shader_stage(&p, "main", &[id(0x3800)], Default::default()).unwrap_err();
        assert!(error.message.contains("类型与原声明不符"), "{error}");
    }
    let wrong = ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::F32(0.5),
    };
    assert!(
        specialize_shader_stage(&program(), "main", &[wrong], Default::default())
            .unwrap_err()
            .message
            .contains("类型与原声明不符")
    );
}
#[test]
fn duplicate_name_id_and_unknown_selectors_are_not_washed_into_one_value() {
    let p = program();
    let duplicate = [
        id(0x3800),
        value(ShaderModuleOverrideSelector::Name("amount".into()), 0x3800),
    ];
    assert!(
        specialize_shader_stage(&p, "main", &duplicate, Default::default())
            .unwrap_err()
            .message
            .contains("重复")
    );
    for selector in [
        ShaderModuleOverrideSelector::Id(8),
        ShaderModuleOverrideSelector::Name("missing".into()),
    ] {
        let error =
            specialize_shader_stage(&p, "main", &[value(selector, 0x3800)], Default::default())
                .unwrap_err();
        assert!(error.message.contains("未知override"), "{error}");
    }
}
#[test]
fn python_half_default_and_explicit_bits_use_the_same_stage_path() {
    let p=crate::frontend::compile_python_module("enable(\"f16\")\namount:f16=override(f16(.5),id=7)\noutput:array[f16]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=amount\n","位覆盖.xsl",&options()).unwrap();
    assert_eq!(stage(&p, &[]).digest(), stage(&p, &[id(0x3800)]).digest());
    assert_eq!(stored_bits(&stage(&p, &[id(0x3c00)])), 0x3c00);
}

#[test]
fn selected_vertex_ignores_unused_valid_half_value_but_fragment_effective_identity_changes() {
    let p=compile_shader_module("enable f16; @id(7) override amount:f16=0.5h; @vertex fn vs()->@builtin(position) vec4<f32>{return vec4<f32>(0.0,0.0,0.0,1.0);} @fragment fn fs()->@location(0) vec4<f32>{return vec4<f32>(f32(amount));}","选阶段.wgsl",&options()).unwrap();
    let selected = |entry: &str, values: &[ShaderModuleOverrideValue]| {
        specialize_shader_stage(&p, entry, values, Default::default()).unwrap()
    };
    let explicit = [id(0x3c00)];
    let vertex_default = selected("vs", &[]);
    let vertex_explicit = selected("vs", &explicit);
    assert_eq!(vertex_default.digest(), vertex_explicit.digest());
    assert!(vertex_explicit.naga29_module().overrides.is_empty());
    assert_ne!(
        selected("fs", &[]).digest(),
        selected("fs", &explicit).digest()
    );
}
