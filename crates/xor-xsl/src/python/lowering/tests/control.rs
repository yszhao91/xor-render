//! 循环、短路和确定赋值走相同控制流，不静态展开或select伪造。
use super::*;
#[test]
fn dynamic_range_while_break_continue_else_and_early_return_compile() {
    let program = compile(
        r#"
def sum_values(limit: int) -> float:
    total = 0.0
    for i in range(-3, limit, 2):
        i += 1
        if i == 2:
            continue
        if i > 6:
            break
        total += float(i)
    else:
        total += 0.2
    n = 0
    while n < limit:
        n += 1
        if n == 3:
            break
    else:
        total += 0.3
    if total < 0.0:
        return 0.0
    return total
def material():
    return surface(roughness=sum_values(int(param("roughness") * 9.0)))
"#,
    );
    let reflection = program.as_wgsl().unwrap().reflection();
    assert!(reflection.has_loops);
    assert!(reflection.function_count >= 2);
}
#[test]
fn range_boundaries_do_not_wrap_after_the_last_iteration() {
    for expression in [
        "range(2147483646,2147483647,2)",
        "range(-2147483647,-2147483648,-2)",
        "range(u32(4294967294),u32(4294967295),2)",
        "range(u32(5))",
    ] {
        let source = format!(
            "def material():\n    x = 0.0\n    for i in {expression}:\n        x += 1.0\n    return surface(roughness=x)\n"
        );
        let program = compile(&source);
        let wgsl = program.as_wgsl().unwrap().author_source();
        assert!(wgsl.contains("continuing"));
        assert!(wgsl.contains("break if"));
    }
}
#[test]
fn branch_scope_short_circuit_and_forward_early_returns_compile() {
    compile(
        r#"
def choose(flag: bool):
    if flag:
        value = 0.2
    elif param("metallic") > 0.5:
        value = 0.4
    else:
        return 0.6
    return value
def positive(x: float) -> bool:
    return x > 0.0
def material():
    flag = positive(param("roughness")) and positive(uv().x) or positive(uv().y)
    x = choose(flag) if flag else choose(False)
    return surface(roughness=x)
"#,
    );
    reject(
        "def material():\n    if uv().x > 0.5:\n        x = 0.1\n    return surface(roughness=x)",
        "所有路径赋值",
    );
    reject(
        "def helper(flag):\n    if flag:\n        return 1.0\ndef material():\n    return surface(roughness=helper(True))",
        "所有执行路径",
    );
}
#[test]
fn explicit_texture_gradients_remain_legal_inside_varying_branch() {
    let program = compile(
        r#"
def material():
    coord = uv()
    dx = vec2(0.01,0.0)
    dy = vec2(0.0,0.01)
    color = vec3(0.0)
    if coord.x > 0.5:
        color = texture_grad("base_color",coord,dx,dy).rgb
    return surface(base_color=color)
"#,
    );
    assert_eq!(program.texture_mask(), 1);
}
#[test]
fn chained_assignment_evaluates_rhs_once_before_mutating_any_target() {
    let program = compile(
        "def material():\n    a = 1\n    a = b = a + 1\n    return surface(roughness=float(a + b))\n",
    );
    let source = program.as_wgsl().unwrap().author_source();
    assert_eq!(source.matches(" + 1i").count(), 1, "{source}");
}
#[test]
fn local_shadowing_never_reads_global_constant_before_local_assignment() {
    reject(
        "x = 0.5\ndef material():\n    if uv().x > 0.5:\n        x = 0.1\n    return surface(roughness=x)",
        "所有路径赋值",
    );
    reject(
        "x = 0.5\ndef material():\n    y = x\n    x = 0.1\n    return surface(roughness=y)",
        "所有路径赋值",
    );
}
