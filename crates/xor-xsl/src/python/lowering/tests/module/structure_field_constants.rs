//! 只为前置纯常量增加字段长度上下文；正常局部和普通名称表继续按原规则解析。
use super::*;

const NAMED: &str = include_str!("struct_field_const.xsl");

#[test]
fn prior_pure_values_and_typed_projections_match_literal_layout() {
    let source = NAMED
        .replace(
            "BASE = u32(2)",
            "BIT_VALUES = [u32(1), u32(2)]\nBASE: u32 = BIT_VALUES[1]",
        )
        .replace(
            "values: array[u32, WIDTH]",
            "values: array[u32, WIDTH]\n    nested: array[array[u32, WIDTH], WIDTH - BASE]",
        );
    let actual = compile(&source);
    let literal = compile(
        &source
            .replace("array[u32, WIDTH]", "array[u32, 3]")
            .replace("WIDTH - BASE", "1"),
    );
    assert_eq!(actual.source(), literal.source());
    let native = crate::shader_module::compile_shader_module(
        include_str!("struct_field_const.wgsl"),
        "原生结构字段.wgsl",
        &ShaderModuleOptions::default(),
    )
    .unwrap();
    let original = compile(NAMED);
    assert_eq!(
        original.reflection().resources,
        native.reflection().resources
    );
}

#[test]
fn a_precomputed_value_does_not_escape_regular_declaration_order_or_local_shadow() {
    let index = NAMED.find("WIDTH =").unwrap();
    let earlier = format!("{}PREMATURE = WIDTH\n{}", &NAMED[..index], &NAMED[index..]);
    let error = compile_python_module(&earlier, "结构作用域.xsl", &ShaderModuleOptions::default())
        .unwrap_err();
    assert_eq!(error.line, 2);
    assert!(error.message.contains("变量未定义"));

    let source = NAMED.replace("    output_words[0] = ", "    WIDTH = u32(9)\n    local: array[u32, WIDTH] = [u32(3), u32(5), u32(7)]\n    output_words[0] = WIDTH + local[0] + ");
    let generated = compile(&source);
    assert!(generated.source().contains("array<u32, 3>"));
    let unshadowed = source
        .replace("    WIDTH = u32(9)", "    OTHER = u32(9)")
        .replace("output_words[0] = WIDTH +", "output_words[0] = OTHER +");
    assert_eq!(generated.source(), compile(&unshadowed).source());

    let asserted = NAMED.replace(
        "    output_words[0] =",
        "    if True:\n        assert WIDTH == u32(3)\n    output_words[0] =",
    );
    assert!(compile(&asserted).source().contains("const_assert"));
    reject(&asserted.replace("== u32(3)", "== u32(4)"), "const_assert");
}

#[test]
fn unsupported_field_dependencies_are_not_mistaken_for_creation_constants() {
    for (replacement, expected, line) in [
        ("WIDTH = u32(0)", "固定数组长度", 5),
        ("WIDTH = i32(-1)", "固定数组长度", 5),
        ("WIDTH = f32(3)", "i32或u32", 5),
        (
            "WIDTH: u32 = override(3, id=7)",
            "不能读取资源、override",
            5,
        ),
        ("WIDTH: u32 = private()", "不能读取资源、override", 5),
        ("WIDTH = LATER\nLATER = u32(3)", "先声明", 2),
    ] {
        let source = NAMED.replace("WIDTH = BASE + u32(1)", replacement);
        let error =
            compile_python_module(&source, "着色/字段.xsl", &ShaderModuleOptions::default())
                .unwrap_err();
        assert_eq!(error.filename, "着色/字段.xsl");
        assert_eq!(error.line, line);
        assert!(error.message.contains(expected), "{error}");
    }

    let later = NAMED
        .replace("WIDTH = BASE + u32(1)\n", "")
        .replace("input_row: Row", "WIDTH = BASE + u32(1)\ninput_row: Row");
    reject(&later, "先声明");
    let recurse = NAMED.replace("class Row:\n", "class Row:\n    recursive: Row\n");
    reject(&recurse, "结构含递归");
    reject(
        &NAMED.replace("WIDTH = BASE + u32(1)", "WIDTH = Row().values[0]"),
        "暂不读取结构值构造依赖",
    );
}
