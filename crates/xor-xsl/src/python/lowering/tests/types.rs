//! 类型、函数实例化及前向声明均经真实Naga验证。
use super::*;
#[test]
fn typed_functions_forward_calls_keywords_defaults_and_static_resource_arguments() {
    let program = compile(
        r#"
def material():
    a = transform(0.2, amount=0.3)
    b = transform(vec3(0.2), bias=vec3(0.1), amount=0.3)
    return surface(base_color=b * a, roughness=fetch("roughness", fallback=0.5))
def fetch(name, *, fallback: float=0.2) -> float:
    return fallback if name_flag(name) else 0.4
def name_flag(name):
    return param(name) > 0.2
def transform(value, /, bias=0.1, *, amount=0.5):
    return value * amount + bias
"#,
    );
    let reflection = program.as_wgsl().unwrap().reflection();
    assert!(reflection.function_count >= 5);
}
#[test]
fn structs_arrays_matrices_and_integer_vectors_preserve_real_types() {
    let program = compile(
        r#"
class Layer:
    tint: vec3
    weights: array[float, 3]
def tint(layer: Layer, basis: mat3) -> vec3:
    layer.weights[1] = 0.4
    return basis @ layer.tint * layer.weights[1]
def material():
    a: array[int, 3] = [1, 2, 3]
    a[0] += a[2]
    mask = ivec3(1, 2, 3) & ivec3(3)
    bits: u32 = u32(5)
    bits >>= u32(1)
    visible = all(bvec3(True)) and any(bvec2(True, False))
    layer = Layer(vec3(float(a[0])), [0.1, 0.2, 0.3])
    color = tint(layer, mat3(1.0))
    color.x = float(mask.x + int(bits))
    return surface(base_color=color if visible else vec3(0.0))
"#,
    );
    let wgsl = program.as_wgsl().unwrap().author_source();
    for expected in ["array<i32, 3>", "mat3x3<f32>", "vec3<i32>", "vec3<bool>"] {
        assert!(wgsl.contains(expected), "missing {expected}\n{wgsl}");
    }
}
#[test]
fn integers_keep_floor_division_modulo_minimum_and_power_types() {
    let program = compile(
        r#"
def material():
    low: int = -2147483648
    a: int = -7 // 3
    b: int = 7 % -3
    c: u32 = u32(2) ** u32(4)
    d = 2 ** 5
    return surface(roughness=float(a + b + int(c) + d) + float(low))
"#,
    );
    assert!(program.as_wgsl().unwrap().reflection().has_loops);
}
#[test]
fn invalid_types_bounds_bindings_and_recursion_have_author_diagnostics() {
    for (source, expected) in [
        (
            "def material():\n    a=[1,2]\n    return surface(roughness=float(a[2]))",
            "越界",
        ),
        (
            "def material():\n    x = 1 / 0\n    return surface()",
            "静态零",
        ),
        (
            "def f(x):\n    return f(x)\ndef material():\n    return surface(roughness=f(1.0))",
            "递归",
        ),
        (
            "def f(x, /):\n    return x\ndef material():\n    return surface(roughness=f(x=1.0))",
            "位置专用",
        ),
        (
            "def f(x):\n    return x\ndef material():\n    return surface(roughness=f(1.0,x=2.0))",
            "重复",
        ),
        (
            "def f(x=uv()):\n    return x\ndef material():\n    return surface(base_color=vec3(f().x))",
            "GPU上下文",
        ),
        (
            "import os\ndef material():\n    return surface()",
            "模块只允许",
        ),
    ] {
        reject(source, expected);
    }
}
#[test]
fn pure_module_constructor_constants_and_default_values_do_not_read_gpu() {
    compile(
        r#"
TINT = vec3(0.2, 0.3, 0.4)
AMOUNT = max(0.2, 0.3)
def tint(value=TINT, amount=AMOUNT):
    return value * amount
def material():
    return surface(base_color=tint())
"#,
    );
    reject(
        "def material():\n    return missing_shader_function()",
        "未知函数",
    );
    reject(
        "PARAMETERS = {\"roughness\": 0.2}\ndef material():\n    return surface()",
        "材质参数与资源绑定归.xmt",
    );
}
#[test]
fn shared_type_dag_validates_each_subgraph_once_and_rejects_actual_cycle() {
    let mut source = "class Layer0:\n    value: float\n".to_string();
    for depth in 1..=30 {
        source.push_str(&format!(
            "class Layer{depth}:\n    a: Layer{}\n    b: Layer{}\n",
            depth - 1,
            depth - 1
        ));
    }
    source.push_str("def material():\n    return surface()\n");
    // 这里只验证类型依赖DAG；巨型值布局仍须经过共同Naga的独立大小准入。
    let suite = crate::python::parser::parse(&source, "shared-types.xsl").unwrap();
    assert!(crate::python::lowering::lower(&source, "shared-types.xsl", &suite).is_ok());
    reject(
        "class A:\n    child: B\nclass B:\n    child: A\ndef material():\n    return surface()",
        "结构含递归",
    );
}
