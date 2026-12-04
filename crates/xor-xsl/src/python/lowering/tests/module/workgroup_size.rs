//! 阶段尺寸只由共同Core特化求值；未访问的必需常量不影响另一个入口。
use super::*;
use crate::shader_module::{
    ShaderModuleOverrideSelector, ShaderModuleOverrideValue, ShaderModuleScalarValue,
    compile_shader_module, specialize_shader_stage,
};

const PYTHON: &str = include_str!("workgroup_size.xsl");
const WGSL: &str = include_str!("workgroup_size.wgsl");

fn width(value: u32) -> ShaderModuleOverrideValue {
    ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::U32(value),
    }
}

#[test]
fn creation_size_matches_native_after_entry_specialization() {
    let python = compile(PYTHON);
    let wgsl =
        compile_shader_module(WGSL, "创建期尺寸.wgsl", &ShaderModuleOptions::default()).unwrap();
    for module in [python, wgsl] {
        let entry = module
            .reflection()
            .entries
            .iter()
            .find(|entry| entry.name == "main")
            .unwrap();
        assert_eq!(entry.workgroup_size_overridable, [true, false, false]);
        assert_eq!(&entry.workgroup_size[1..], &[2, 1]);
        for (value, expected) in [(2, [4, 2, 1]), (3, [6, 2, 1])] {
            let stage =
                specialize_shader_stage(&module, "main", &[width(value)], Default::default())
                    .unwrap();
            let reflected = &stage.reflection().entries[0];
            assert_eq!(reflected.workgroup_size, expected);
            assert_eq!(reflected.workgroup_size_overridable, [false; 3]);
            assert_eq!(
                stage.naga29_module().entry_points[0].workgroup_size,
                expected
            );
        }

        let missing =
            specialize_shader_stage(&module, "main", &[], Default::default()).unwrap_err();
        assert!(missing.message.contains("override特化失败"), "{missing}");
        let zero =
            specialize_shader_stage(&module, "main", &[width(0)], Default::default()).unwrap_err();
        assert!(zero.message.contains("strictly positive"), "{zero}");
        let independent =
            specialize_shader_stage(&module, "independent", &[], Default::default()).unwrap();
        assert_eq!(independent.reflection().entries[0].workgroup_size, [1; 3]);
    }
}

#[test]
fn signed_const_expression_and_original_literals_keep_positive_fixed_axes() {
    let source = "@compute(workgroup_size=(2 * 3, 4, 1))\ndef main()->None:\n    pass\n";
    assert_eq!(
        compile(source).reflection().entries[0].workgroup_size,
        [6, 4, 1]
    );
    let literals = source.replace("2 * 3", "6");
    assert!(
        compile(&literals)
            .source()
            .contains("@workgroup_size(6, 4, 1)")
    );
}

#[test]
fn wrong_creation_stage_type_and_axis_signedness_report_the_python_location() {
    for (expression, expected) in [
        ("output_words[0]", "不能读取GPU地址空间"),
        ("1.5", "i32或u32创建期表达式"),
        ("True", "i32或u32创建期表达式"),
        ("i32(width)", "三个维度须共用i32或u32"),
        ("0", "必须大于零"),
    ] {
        let source = PYTHON.replace("width * factor", expression);
        let error =
            compile_python_module(&source, "创建/尺寸.xsl", &ShaderModuleOptions::default())
                .unwrap_err();
        assert_eq!(error.filename, "创建/尺寸.xsl");
        assert_eq!(error.line, 5);
        assert!(
            error.column > 0 && error.message.contains(expected),
            "{error}"
        );
    }
}
