//! 核对两语言反射、真实特化长度以及前端作用域错误位置。
use super::*;
use crate::shader_module::{
    ShaderModuleOverrideSelector, ShaderModuleOverrideValue, ShaderModuleScalarValue,
    compile_shader_module, specialize_shader_stage,
};

const PY: &str = include_str!("creation_arrays.xsl");
const WGSL: &str = include_str!("creation_arrays.wgsl");

#[test]
fn creation_array_count_uses_shared_specialization_and_layout() {
    let native =
        compile_shader_module(WGSL, "arrays.wgsl", &ShaderModuleOptions::default()).unwrap();
    let python = compile(PY);
    assert!(
        python
            .source()
            .contains("var<private> offsets: array<u32, 4>")
    );
    for module in [native, python] {
        let entry = &module.reflection().entries[0];
        assert!(entry.workgroup_storage_overridable);
        assert_eq!(entry.workgroup_storage_bytes, None);
        for (width, expected_bytes) in [(2, 16), (3, 32)] {
            let values = [ShaderModuleOverrideValue {
                selector: ShaderModuleOverrideSelector::Id(7),
                value: ShaderModuleScalarValue::U32(width),
            }];
            let stage =
                specialize_shader_stage(&module, "main", &values, Default::default()).unwrap();
            let entry = &stage.reflection().entries[0];
            assert!(!entry.workgroup_storage_overridable);
            assert_eq!(entry.workgroup_storage_bytes, Some(expected_bytes));
        }
        assert!(specialize_shader_stage(&module, "main", &[], Default::default()).is_err());
    }
}

#[test]
fn creation_fixed_const_count_preserves_array_copy_len_and_static_index_checks() {
    let source = PY.replace(
        "    output_words[lane] = scratch[u32(3) - lane] + u32(len(offsets))",
        "    copied: array[u32, 4] = offsets\n    output_words[lane] = scratch[u32(3) - lane] + u32(len(copied))",
    );
    compile(&source);
    reject(&source.replace("len(copied)", "copied[4]"), "静态下标越界");
}

#[test]
fn creation_array_counts_reject_wrong_type_size_access_and_whole_value_copy() {
    for (old, new, marker) in [
        (
            "fixed_count] = private()",
            "f32(4)] = private()",
            "i32或u32创建期",
        ),
        (
            "fixed_count] = private()",
            "u32(0)] = private()",
            "固定数组长度",
        ),
        (
            "fixed_count] = private()",
            "width] = private()",
            "最外层Workgroup",
        ),
        (
            "scratch[lane] = offsets[lane]",
            "copied = scratch",
            "不能按值复制",
        ),
    ] {
        reject(&PY.replace(old, new), marker);
    }
    let bad = PY.replace(
        "scratch: array[u32, (width * u32(2))] = workgroup()",
        "scratch: array[u32, duration[0]] = workgroup()",
    );
    let bad = format!("duration: array[u32] = storage(group=0,binding=1,access=\"read\")\n{bad}");
    let error =
        compile_python_module(&bad, "中文/数组.xsl", &ShaderModuleOptions::default()).unwrap_err();
    assert_eq!((error.filename.as_str(), error.line), ("中文/数组.xsl", 4));
    assert!(error.message.contains("不能读取GPU地址空间"), "{error}");
}
