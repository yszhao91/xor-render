//! 唯一语言字段目录的Renderer适配：只保原内部别名，不复制位置、类型或连接位。
use super::{reachability, ProgramConsumer};
use xor_asset::{CompiledMaterialGraph, MaterialGraphOperation as Op};
use xor_xsl::{MaterialFieldDescriptor, MaterialParameterType, MaterialSurfaceField as F};

pub(super) fn fields(
    consumer: ProgramConsumer,
) -> impl Iterator<Item = &'static MaterialFieldDescriptor> {
    xor_xsl::material_fields().iter().filter(move |d| {
        d.surface.is_some_and(|s| {
            matches!(consumer, ProgramConsumer::Main)
                || matches!(s.field, F::Roughness | F::NormalWorld)
        })
    })
}
pub(super) fn member(d: &MaterialFieldDescriptor) -> &'static str {
    match d.surface.expect("表面目录").field {
        F::BaseColor => "base",
        F::NormalWorld => "normal",
        _ => d.name,
    }
}
pub(super) fn declarations() -> String {
    let mut declarations = String::from("struct AuthorSurface {\n");
    for d in fields(ProgramConsumer::Main) {
        declarations.push_str(&format!(
            "{}:{},\n",
            member(d),
            d.surface
                .expect("表面目录")
                .location
                .value_type
                .wgsl_type_name()
        ));
    }
    declarations.push_str("connected:u32,\n}\n");
    declarations
}
pub(super) fn write_value(
    code: &mut String,
    d: &MaterialFieldDescriptor,
    value: &str,
    valid: &str,
) {
    let port = d.surface.expect("表面目录");
    let guard = match port.field {
        F::SpecularFactor => "ag_valid_specular_factor",
        F::SpecularColor => "ag_valid_specular_color",
        F::Ior => "ag_valid_ior",
        _ => {
            if port.location.value_type == MaterialParameterType::Vec3 {
                "ag_finite3"
            } else {
                "ag_finite"
            }
        }
    };
    let target = member(d);
    let bit = port.connected_bit();
    code.push_str(&format!("if {valid} && {guard}({value}) {{author_result.{target}={value};author_result.connected|={bit}u;}}\n"));
}
pub(super) fn graph_outputs(
    graph: &CompiledMaterialGraph,
    consumer: ProgramConsumer,
    prefix: &str,
) -> String {
    let mut code = String::new();
    for d in fields(consumer) {
        if let Some(node) = graph.outputs().node(d.surface.expect("表面目录").field) {
            let mut valid = String::from("true");
            for (i, needed) in reachability::root(graph, node).into_iter().enumerate() {
                if needed && matches!(&graph.instructions()[i].operation, Op::Sample { .. }) {
                    valid.push_str(&format!(" && {prefix}_s{i}.valid"));
                }
            }
            write_value(&mut code, d, &format!("{prefix}_n{node}"), &valid);
        }
    }
    code
}
