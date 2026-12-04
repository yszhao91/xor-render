//! Surface只访问roughness祖先；Main其它输出的扩展槽不会误伤AOV族。
use super::{expression, ProgramConsumer};
use crate::canvas_wgpu::CanvasRenderError;
use xor_asset::CompiledMaterialGraph;
fn mark(graph: &CompiledMaterialGraph, node: u32, marked: &mut [bool]) {
    if marked[node as usize] {
        return;
    }
    marked[node as usize] = true;
    for r in graph.instructions()[node as usize].operation.references() {
        mark(graph, r, marked);
    }
}
pub(super) fn reachable(graph: &CompiledMaterialGraph, consumer: ProgramConsumer) -> Vec<bool> {
    let mut result = vec![false; graph.instructions().len()];
    let o = graph.outputs();
    for descriptor in super::fields::fields(consumer) {
        if let Some(node) = o.node(descriptor.surface.expect("输出目录").field) {
            mark(graph, node, &mut result);
        }
    }
    result
}
pub(super) fn root(graph: &CompiledMaterialGraph, node: u32) -> Vec<bool> {
    let mut marked = vec![false; graph.instructions().len()];
    mark(graph, node, &mut marked);
    marked
}
pub(super) fn uv_prelude(
    graph: &CompiledMaterialGraph,
    node: u32,
    name: &str,
) -> Result<String, CanvasRenderError> {
    let mut marked = vec![false; graph.instructions().len()];
    mark(graph, node, &mut marked);
    let prefix = format!("{name}_p");
    let mut source = String::new();
    for (index, needed) in marked.into_iter().enumerate() {
        if needed {
            source.push_str(&format!(
                "let {prefix}{index}={};\n",
                expression::expression(graph, index, &prefix, "author_material")?
            ));
        }
    }
    source.push_str(&format!("let {name}={prefix}{node};\n"));
    Ok(source)
}
