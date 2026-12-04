//! 用公开数据合同测试绑定，不通过Renderer内部假对象或Shader常量模拟实例覆盖。
use super::*;
use crate::parameter_interface::{
    MaterialParameterDeclaration as Declaration, MaterialParameterInterface as Interface,
    MaterialParameterType as Type, MaterialParameterValue as Value,
};

mod inheritance;
mod validation;

fn interface(values: &[(&str, Value)]) -> Interface {
    Interface::new(
        values
            .iter()
            .map(|(name, value)| Declaration::new((*name).into(), value.clone()).unwrap())
            .collect(),
    )
    .unwrap()
}
fn operations(values: Vec<MaterialParameterOverride>) -> MaterialParameterOverrides {
    MaterialParameterOverrides::new(values).unwrap()
}
fn set(name: &str, value: Value) -> MaterialParameterOverride {
    MaterialParameterOverride::Set {
        name: name.into(),
        value,
    }
}
fn reset(name: &str) -> MaterialParameterOverride {
    MaterialParameterOverride::Reset { name: name.into() }
}
fn value(interface: &Interface, bindings: &MaterialParameterBindings, name: &str) -> Value {
    let slot = interface.slot(name).unwrap();
    Value::from_cell(
        interface.get(name).unwrap().value_type(),
        bindings.cells()[slot],
    )
    .unwrap()
}

#[test]
fn empty_contract_has_no_heap_or_layout_and_never_creates_hidden_defaults() {
    let bindings = MaterialParameterBindings::resolve(
        &Interface::default(),
        None,
        &MaterialParameterOverrides::default(),
    )
    .unwrap();
    assert!(bindings.cells().is_empty());
    assert_eq!(bindings.layout_digest(), [0; 32]);
    assert_eq!(bindings.logical_bytes(), 0);
    assert_eq!(bindings.allocation_key(), None);
}

#[test]
fn defaults_and_overrides_preserve_all_seven_types_and_actual_cell_order() {
    let interface = interface(&[
        ("bool", Value::Bool(false)),
        ("i32", Value::I32(i32::MIN)),
        ("u32", Value::U32(u32::MAX)),
        ("f32", Value::F32(-0.0)),
        ("v2", Value::Vec2([0.25, -0.0])),
        ("v3", Value::Vec3([1., 2., 3.])),
        ("v4", Value::Vec4([4., 5., 6., 7.])),
    ]);
    let defaults = MaterialParameterBindings::resolve(
        &interface,
        None,
        &MaterialParameterOverrides::default(),
    )
    .unwrap();
    assert_eq!(
        defaults.cells(),
        interface.default_cells().collect::<Vec<_>>()
    );
    assert_eq!(defaults.layout_digest(), interface.layout_digest());
    let changed = MaterialParameterBindings::resolve(
        &interface,
        Some(&defaults),
        &operations(vec![
            set("bool", Value::Bool(true)),
            set("i32", Value::I32(-17)),
            set("u32", Value::U32(16_777_217)),
            set("f32", Value::F32(0.0)),
        ]),
    )
    .unwrap();
    assert_eq!(value(&interface, &changed, "bool"), Value::Bool(true));
    assert_eq!(value(&interface, &changed, "i32"), Value::I32(-17));
    assert_eq!(value(&interface, &changed, "u32"), Value::U32(16_777_217));
    assert_eq!(value(&interface, &defaults, "f32"), Value::F32(-0.0));
    assert_eq!(value(&interface, &changed, "f32"), Value::F32(0.0));
    assert_ne!(changed.allocation_key(), defaults.allocation_key());
    assert_eq!(
        defaults.cells()[interface.slot("u32").unwrap()][0],
        u32::MAX
    );
    assert!(changed.logical_bytes() >= changed.cells().len() * 16);
    assert_ne!(Type::I32, Type::F32);
}
