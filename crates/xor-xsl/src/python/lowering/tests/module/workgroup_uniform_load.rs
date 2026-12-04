//! 共同Core承接真实同步、非一致输入拒绝和必需阶段覆盖。
use super::*;
use crate::shader_module::{
    ShaderModuleOverrideSelector, ShaderModuleOverrideValue, ShaderModuleScalarValue,
    compile_shader_module, specialize_shader_stage,
};

const PYTHON: &str = include_str!("workgroup_uniform_load.xsl");
const WGSL: &str = include_str!("workgroup_uniform_load.wgsl");

#[test]
fn workgroup_uniform_load_keeps_copyable_and_atomic_results_in_shared_ir() {
    let python = compile(PYTHON);
    let wgsl = compile_shader_module(WGSL, "广播.wgsl", &ShaderModuleOptions::default()).unwrap();
    for module in [python, wgsl] {
        let [seed] = module.reflection().overrides.as_slice() else {
            panic!("只声明一个必需的覆盖值");
        };
        assert_eq!(seed.name.as_deref(), Some("seed"));
        assert_eq!(seed.id, Some(7));
        assert!(!seed.has_default);
        let missing =
            specialize_shader_stage(&module, "main", &[], Default::default()).unwrap_err();
        assert!(missing.message.contains("override特化失败"), "{missing}");
        let value = ShaderModuleOverrideValue {
            selector: ShaderModuleOverrideSelector::Id(7),
            value: ShaderModuleScalarValue::U32(19),
        };
        let stage = specialize_shader_stage(&module, "main", &[value], Default::default()).unwrap();
        assert_eq!(
            stage.naga29_module().entry_points[0]
                .function
                .body
                .iter()
                .filter(|statement| matches!(
                    statement,
                    naga::Statement::WorkGroupUniformLoad { .. }
                ))
                .count(),
            2
        );
    }
}

#[test]
fn override_without_id_uses_the_declared_pipeline_constant_name() {
    let module = compile(&PYTHON.replace("override(id=7)", "override()"));
    let seed = &module.reflection().overrides[0];
    assert!(!seed.has_default && seed.id.is_none());
    let value = ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Name("seed".into()),
        value: ShaderModuleScalarValue::U32(19),
    };
    specialize_shader_stage(&module, "main", &[value], Default::default()).unwrap();
    reject(
        &PYTHON.replace("override(id=7)", "override(3, 4, id=7)"),
        "至多接受一个",
    );
}

#[test]
fn workgroup_uniform_load_rejects_wrong_space_and_aggregate_atomics() {
    reject(
        &PYTHON.replace("address_of(pairs[0]))", "address_of(output_words[0]))"),
        "需要Workgroup",
    );
    reject(
        &PYTHON
            .replace("counter: atomic[u32]", "counter: array[atomic[u32], 2]")
            .replace(
                "atomic_store(address_of(counter)",
                "atomic_store(address_of(counter[0])",
            ),
        "需要可构造值",
    );
}

#[test]
fn workgroup_uniform_load_rejects_divergent_control_and_pointer() {
    reject(
        &PYTHON.replace(
            "    pair = workgroup_uniform_load(address_of(pairs[0]))",
            "    pair = uvec2(u32(0), u32(0))\n    if lane == u32(0):\n        pair = workgroup_uniform_load(address_of(pairs[0]))",
        ),
        "非一致",
    );
    reject(
        &PYTHON.replace("address_of(pairs[0]))", "address_of(pairs[lane % u32(2)]))"),
        "一致的指针",
    );
}
