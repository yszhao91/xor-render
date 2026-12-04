//! Native只使用同一typed接口和Host导入，不把override或stub零当实例值。
use super::*;
use crate::{
    MaterialParameterDeclaration as Declaration, MaterialParameterInterface as Interface,
    MaterialParameterValue as Value,
};
use std::sync::Arc;
fn options(values: &[(&str, Value)]) -> NativeWgslOptions {
    NativeWgslOptions {
        interface: Arc::new(
            Interface::new(
                values
                    .iter()
                    .map(|(name, value)| Declaration::new((*name).into(), value.clone()).unwrap())
                    .collect(),
            )
            .unwrap(),
        ),
        ..Default::default()
    }
}
#[test]
fn native_parameter_import_has_real_span_type_reachability_and_descriptor_identity() {
    let options = options(&[("unused", Value::Bool(false)), ("增益", Value::F32(0.25))]);
    let declaration = options.interface.get("增益").unwrap();
    let source = SIMPLE.replace(
        "p.roughness;",
        &format!("{}(p);", declaration.native_symbol()),
    );
    let program = compile(&source, "native-parameter.wgsl", &options).unwrap();
    let slot = options.interface.slot("增益").unwrap();
    assert_eq!(program.reflection().named_parameter_mask, 1u32 << slot);
    let emission = program.emission().unwrap();
    assert_eq!(emission.parameter_imports.len(), 1);
    let import = &emission.parameter_imports[0];
    assert_eq!(import.parameter_name, "增益");
    assert_eq!(import.slot, slot as u32);
    assert_eq!(import.value_type, crate::MaterialParameterType::F32);
    assert!(import.used_by_material);
    let declaration = &emission.source[import.range.clone()];
    assert!(
        declaration.starts_with("fn ")
            && declaration.contains(&import.name)
            && declaration.trim_end().ends_with('}')
    );
    let module = compiler::parse(&emission.source).unwrap();
    let ty = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some(emission.exports.parameters.as_str()))
        .unwrap()
        .1;
    let naga::TypeInner::Struct { members, .. } = &ty.inner else {
        panic!("parameters必须是struct")
    };
    assert_eq!(members.len(), 11);
    assert_eq!(
        members[7].name.as_ref(),
        Some(&emission.exports.parameter_descriptor_field)
    );
    assert!(program.logical_bytes() >= program.parameter_interface().logical_bytes());
}
#[test]
fn all_typed_import_signatures_compile_and_default_edits_change_single_digest() {
    for value in [
        Value::Bool(false),
        Value::I32(i32::MIN),
        Value::U32(u32::MAX),
        Value::F32(-0.0),
        Value::Vec2([0.0; 2]),
        Value::Vec3([0.0; 3]),
        Value::Vec4([0.0; 4]),
    ] {
        let options = options(&[("value", value)]);
        let declaration = options.interface.get("value").unwrap();
        let source = SIMPLE.replace(
            "var result",
            &format!("let user={} (p); var result", declaration.native_symbol()),
        );
        let program = compile(&source, "typed-import.wgsl", &options).unwrap();
        assert_eq!(program.reflection().named_parameter_mask, 1);
        assert_eq!(
            program.emission().unwrap().parameter_imports[0].value_type,
            declaration.value_type()
        );
    }
    let first = compile(
        SIMPLE,
        "default.wgsl",
        &options(&[("gain", Value::F32(0.5))]),
    )
    .unwrap();
    let second = compile(
        SIMPLE,
        "default.wgsl",
        &options(&[("gain", Value::F32(0.6))]),
    )
    .unwrap();
    assert_ne!(first.digest(), second.digest());
    assert_ne!(first, second);
    assert_eq!(
        first.reflection().named_parameter_mask,
        0,
        "仅声明不要求读取银行"
    );
}
#[test]
fn author_cannot_define_parameter_stub_and_default_false_remains_varying() {
    let options = options(&[("flag", Value::Bool(false))]);
    let symbol = options.interface.get("flag").unwrap().native_symbol();
    let fake = format!("fn {symbol}(p:XorMaterialParameters)->bool{{return false;}}\n{SIMPLE}");
    assert!(compile(&fake, "fake.wgsl", &options).is_err());
    let varying = SIMPLE.replace(
        "var result",
        &format!("if {symbol}(p){{let value=dpdx(input.uv0.x);}} var result"),
    );
    let error = compile(&varying, "varying-parameter.wgsl", &options).unwrap_err();
    assert!(error.message.contains("非一致控制流"), "{error}");
}
