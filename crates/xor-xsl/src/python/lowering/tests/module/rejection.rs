//! 类型/地址空间权限与共同核诊断负控，失败不换语言或Surface通道。
use super::*;
#[test]
fn readonly_index_and_member_writes_and_runtime_value_copies_are_rejected() {
    reject(
        &KERNEL.replace("tile[lane] = value", "source[lane] = value"),
        "只读",
    );
    reject(
        &KERNEL.replace("tile[lane] = value", "settings.count = value"),
        "只读",
    );
    reject(
        &KERNEL.replace("tile[lane] = value", "copied = source"),
        "runtime数组",
    );
    reject(
        &KERNEL.replace("tile[lane] = value", "copied: array[u32]"),
        "局部变量",
    );
}
#[test]
fn declaration_metadata_and_entry_attributes_are_not_raw_wgsl_escape_hatches() {
    for (before, after, expected) in [
        ("binding=2", "unknown=2", "未知声明"),
        ("access=\"read_write\"", "access=\"write\"", "access"),
        (
            "workgroup_size=(8, 1, 1)",
            "workgroup_size=(0, 1, 1)",
            "大于零",
        ),
        (
            "workgroup_size=(8, 1, 1)",
            "workgroup_size=(settings.count, 1, 1)",
            "不能读取GPU地址空间",
        ),
        (
            "global_invocation_id",
            "global_invocation_id) injected(",
            "标识符",
        ),
        ("@compute", "@unknown", "未知入口"),
    ] {
        reject(&KERNEL.replace(before, after), expected);
    }
}
#[test]
fn module_cannot_borrow_surface_abi_or_execute_host_python() {
    reject(
        &KERNEL.replace("tile[lane] = value", "value = param(\"roughness\")"),
        "Surface适配",
    );
    reject("import os\n", "模块只允许");
    reject(
        "from xsl import compute\ndef material():\n    return surface()\n",
        "@compute入口",
    );
}
#[test]
fn utf8_prefix_and_filename_keep_original_python_permission_location() {
    let source = format!(
        "# 中文前缀不改变字节/字符合同\n{}",
        KERNEL.replace("tile[lane] = value", "source[lane] = value")
    );
    let error = compile_python_module(
        &source,
        "中文目录/原生计算.xsl",
        &ShaderModuleOptions::default(),
    )
    .unwrap_err();
    assert_eq!(error.filename, "中文目录/原生计算.xsl");
    assert_eq!(
        error.line,
        source
            .lines()
            .position(|s| s.contains("source[lane] = value"))
            .unwrap()
            + 1
    );
    assert!(error.message.contains("只读"));
}
#[test]
fn invalid_stage_builtin_and_divergent_barrier_are_rejected_by_the_common_module_core() {
    reject(
        &KERNEL.replace("global_invocation_id", "position"),
        "Module",
    );
    reject(
        &KERNEL.replace(
            "    workgroup_barrier()",
            "    if lane == u32(0):\n        workgroup_barrier()",
        ),
        "Module",
    );
}

#[test]
fn resource_space_binding_and_override_conflicts_reach_the_same_core() {
    reject(&KERNEL.replace("binding=2", "binding=1"), "Module");
    reject(
        &KERNEL.replace("tile: array[u32, 8]", "tile: array[u32]"),
        "Module",
    );
    reject(
        &KERNEL.replace(
            "GAIN: u32 = override(3, id=7)",
            "GAIN: u32 = override(3, id=7)\nOTHER: u32 = override(7, id=7)",
        ),
        "Module",
    );
}

#[test]
fn common_module_error_keeps_utf8_source_filename_and_entry_line() {
    let source = format!(
        "# 中文前缀\n{}",
        KERNEL.replace("global_invocation_id", "position")
    );
    let error = compile_python_module(
        &source,
        "中文目录/入口.xsl",
        &ShaderModuleOptions::default(),
    )
    .unwrap_err();
    assert_eq!(error.filename, "中文目录/入口.xsl");
    assert_eq!(
        error.line,
        source
            .lines()
            .position(|s| s.starts_with("def reverse_words"))
            .unwrap()
            + 1
    );
    assert!(error.message.contains("Module"));
}
