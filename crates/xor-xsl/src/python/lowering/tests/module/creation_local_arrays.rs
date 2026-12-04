//! 函数签名及局部固定数组共用已求值长度与原类型等价关系。
use super::*;

const SOURCE: &str = r#"WIDTH = u32(1) + u32(1)
output_words: array[u32] = storage(group=0, binding=0, access="read_write")
def pair(values: array[u32, WIDTH]) -> array[u32, i32(2)]:
    return [values[1], values[0]]
@compute(workgroup_size=(1, 1, 1))
def main() -> None:
    local: array[array[u32, WIDTH], WIDTH] = [[u32(3), u32(7)], [u32(11), u32(13)]]
    WIDTH = u32(7)
    reshaped: array[u32, (u32(3) - u32(1))] = pair(local[0])
    output_words[0] = reshaped[0] * u32(len(local)) + WIDTH
"#;
const STRUCTURE: &str = r#"class Cell:
    values: array[array[u32, u32(1) + u32(1)], i32(3) - i32(2)]
cell: Cell = private()
output_words: array[u32] = storage(group=0, binding=0, access="read_write")
@compute(workgroup_size=(1, 1, 1))
def main() -> None:
    cell.values[0][1] = u32(19)
    output_words[0] = cell.values[0][1] + u32(len(cell.values))
"#;

#[test]
fn helper_local_and_nested_array_counts_use_module_constants() {
    let compiled = compile(SOURCE);
    assert!(compiled.source().contains("array<array<u32, 2>, 2>"));
    assert!(compiled.source().contains("-> array<u32, 2>"));
    reject(
        &SOURCE.replace("reshaped[0]", "reshaped[2]"),
        "静态下标越界",
    );
}

#[test]
fn runtime_locals_and_pipeline_overrides_cannot_size_value_annotations() {
    for (source, marker) in [
        (
            SOURCE
                .replace(
                    "    WIDTH = u32(7)",
                    "    WIDTH = u32(7)\n    object_size = output_words[0]",
                )
                .replace("(u32(3) - u32(1))", "object_size"),
            "变量未定义",
        ),
        (
            format!(
                "capacity:u32=override(id=7)\n{}",
                SOURCE.replace("(u32(3) - u32(1))", "capacity")
            ),
            "最外层Workgroup",
        ),
    ] {
        // UTF-8 文件名与报错行沿作者 AST，不映射到长度探针。
        let error = compile_python_module(
            &source,
            "中文/局部数组.xsl",
            &ShaderModuleOptions::default(),
        )
        .unwrap_err();
        assert_eq!(error.filename, "中文/局部数组.xsl");
        assert!(
            source
                .lines()
                .nth(error.line - 1)
                .unwrap()
                .contains("reshaped:")
        );
        assert!(error.message.contains(marker), "{error}");
    }
}

#[test]
fn field_array_inline_const_expressions_keep_the_same_layout_as_literals() {
    let actual = compile(STRUCTURE);
    let literal = compile(
        &STRUCTURE
            .replace("u32(1) + u32(1)", "2")
            .replace("i32(3) - i32(2)", "1"),
    );
    assert_eq!(actual.source(), literal.source());
    reject(
        &STRUCTURE.replace("i32(3) - i32(2)", "i32(2) - i32(2)"),
        "固定数组长度",
    );
}
