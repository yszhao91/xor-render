//! 全部调用走公开Python Module/Common Naga；数值另与Rust数学oracle逐word差分。
use super::oracle;
use crate::{frontend::compile_python_module, shader_module::*};
use std::sync::Arc;
pub(super) fn compile(source: &str) -> Arc<CompiledShaderModule> {
    compile_python_module(source, "位运算/作者.xsl", &Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
}
#[test]
fn dynamic_scalar_integer_vectors_all_widths_use_real_bit_math_and_storage() {
    for (source, language) in [
        (include_str!("kernel.xsl"), true),
        (include_str!("kernel.wgsl"), false),
    ] {
        let module = if language {
            compile(source)
        } else {
            compile_shader_module(source, "independent.wgsl", &Default::default()).unwrap()
        };
        let entry = &module.reflection().entries[0];
        assert_eq!(entry.name, "main");
        assert_eq!(entry.workgroup_size, [8, 1, 1]);
        assert_eq!(entry.resources.len(), 2);
        let stage = specialize_shader_stage(&module, "main", &[], Default::default()).unwrap();
        let mut found = std::collections::BTreeSet::new();
        let mut scan = |function: &naga::Function| {
            for (_, expression) in function.expressions.iter() {
                if let naga::Expression::Math { fun, .. } = expression {
                    found.insert(format!("{fun:?}"));
                }
            }
        };
        for (_, function) in stage.naga29_module().functions.iter() {
            scan(function);
        }
        for entry in &stage.naga29_module().entry_points {
            scan(&entry.function);
        }
        for name in [
            "CountLeadingZeros",
            "CountTrailingZeros",
            "CountOneBits",
            "ReverseBits",
            "FirstLeadingBit",
            "FirstTrailingBit",
            "ExtractBits",
            "InsertBits",
        ] {
            assert!(found.contains(name), "{name}");
        }
    }
}
#[test]
fn constant_scalar_results_differential_against_independent_rust_bits() {
    let mut source =
        String::from("output:array[u32]=storage(group=0,binding=0,access=\"read_write\")\n");
    let mut expected = Vec::new();
    for [value, offset, count, newbits] in oracle::INPUT {
        if u64::from(offset) + u64::from(count) > 32 {
            continue;
        }
        for signed in [false, true] {
            let cast = if signed { "i32" } else { "u32" };
            let operand = format!("{cast}(u32({value}))");
            let insert = format!("{cast}(u32({newbits}))");
            let result = oracle::row(value, newbits, offset, count, signed);
            for (i, name) in oracle::NAMES.iter().enumerate() {
                let args = match i {
                    6 => format!("{operand},u32({offset}),u32({count})"),
                    7 => format!("{operand},{insert},u32({offset}),u32({count})"),
                    _ => operand.clone(),
                };
                source.push_str(&format!(
                    "V{}:u32=override(u32({name}({args})),id={})\n",
                    expected.len(),
                    expected.len()
                ));
                expected.push(result[i]);
            }
        }
    }
    source.push_str("@compute(workgroup_size=(1,1,1))\ndef main()->None:\n");
    for i in 0..expected.len() {
        source.push_str(&format!("    output[{i}]=V{i}\n"));
    }
    let module = compile(&source);
    let stage = specialize_shader_stage(&module, "main", &[], Default::default()).unwrap();
    assert_eq!(actual_words(&stage), expected);
}
pub(super) fn actual_words(stage: &SpecializedShaderStage) -> Vec<u32> {
    let ir = stage.naga29_module();
    let entry = &ir.entry_points[0].function;
    let mut actual = Vec::new();
    crate::shader_module::control_flow::visit(&entry.body, |statement| {
        if let naga::Statement::Store { value, .. } = statement {
            let expression = match entry.expressions[*value] {
                naga::Expression::Constant(c) => &ir.global_expressions[ir.constants[c].init],
                _ => &entry.expressions[*value],
            };
            actual.push(match expression {
                naga::Expression::Literal(naga::Literal::U32(v)) => *v,
                naga::Expression::Literal(naga::Literal::I32(v)) => *v as u32,
                other => panic!("Naga已求值特化常量应为真实Literal，不能另造解释器：{other:?}"),
            });
        }
    });
    actual
}
#[test]
fn incorrect_bit_overloads_keep_author_diagnostics_and_no_implicit_float_conversion() {
    for (call, needle) in [
        ("countOneBits(1.0)", "整数向量"),
        ("reverseBits(True)", "整数向量"),
        ("insertBits(u32(1),i32(2),0,1)", "严格同型"),
        ("extractBits(u32(1),i32(output[0]),1)", "offset/count"),
        ("extractBits(u32(1),uvec2(0),1)", "offset/count"),
        ("extractBits(u32(1),20,20)", "不能超过32"),
        ("countOneBits(u32(1),u32(2))", "需要1个"),
    ] {
        let source = format!(
            "output:array[u32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=u32({call})\n"
        );
        let error =
            compile_python_module(&source, "中文位域.xsl", &Default::default()).unwrap_err();
        assert!(error.message.contains(needle), "{error}");
        assert!(error.line > 0 && error.column > 0);
    }
}
