//! 两语言真实输入公开编译；输出数值/设备资格仍由同Host的独立GPU验收裁决。
use super::*;
#[test]
fn complete_numeric_compute_pair_retains_all_packing_operations_and_actual_effects() {
    for program in [
        python(include_str!("kernel.xsl")),
        native(include_str!("kernel.wgsl")),
    ] {
        let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
        assert_eq!(stage.reflection().entries[0].resources.len(), 3);
        let mut math = std::collections::BTreeSet::new();
        let mut select = 0;
        for function in stage
            .naga29_module()
            .functions
            .iter()
            .map(|(_, f)| f)
            .chain(
                stage
                    .naga29_module()
                    .entry_points
                    .iter()
                    .map(|e| &e.function),
            )
        {
            for (_, e) in function.expressions.iter() {
                match e {
                    naga::Expression::Math { fun, .. } => {
                        math.insert(format!("{fun:?}"));
                    }
                    naga::Expression::Select { .. } => {
                        select += 1;
                    }
                    _ => (),
                }
            }
        }
        for name in [
            "Pack4x8snorm",
            "Pack4x8unorm",
            "Pack2x16snorm",
            "Pack2x16unorm",
            "Pack2x16float",
            "Pack4xI8",
            "Pack4xU8",
            "Pack4xI8Clamp",
            "Pack4xU8Clamp",
            "Unpack4x8snorm",
            "Unpack4x8unorm",
            "Unpack2x16snorm",
            "Unpack2x16unorm",
            "Unpack2x16float",
            "Unpack4xI8",
            "Unpack4xU8",
            "Cosh",
            "Sinh",
            "Tanh",
            "Acosh",
            "Asinh",
            "Atanh",
            "Fma",
            "FaceForward",
            "Reflect",
            "Refract",
            "QuantizeToF16",
        ] {
            assert!(math.contains(name), "{name}");
        }
        assert!(select >= 2);
    }
}
#[test]
fn exact_fragment_pair_preserves_two_outputs_and_all_derivative_controls() {
    for program in [
        python(include_str!("derivatives.xsl")),
        native(include_str!("derivatives.wgsl")),
    ] {
        assert_eq!(program.reflection().entries.len(), 3);
        assert!(program.reflection().resources.is_empty());
        for entry in ["fs_a", "fs_b"] {
            specialize_shader_stage(&program, entry, &[], Default::default()).unwrap();
        }
    }
}
