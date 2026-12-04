//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_material_node_creation() {
    let node = MaterialNode::new(0, MaterialNodeType::Color);
    assert_eq!(node.id, 0);
    assert_eq!(node.node_type, MaterialNodeType::Color);
}

#[test]
fn test_texture_sample_node() {
    let node = MaterialNode::new(0, MaterialNodeType::TextureSample);
    assert_eq!(node.inputs.len(), 2);
    assert_eq!(node.outputs.len(), 1);
}

#[test]
fn test_math_node() {
    let node = MaterialNode::new(0, MaterialNodeType::Add);
    assert_eq!(node.inputs.len(), 2);
    assert_eq!(node.outputs.len(), 1);
}

#[test]
fn test_material_graph_add_node() {
    let mut graph = MaterialGraph::new();
    let id = graph.add_node(MaterialNodeType::Color);
    assert_eq!(graph.node_count(), 1);
    assert!(graph.get_node(id).is_some());
}

#[test]
fn test_material_graph_remove_node() {
    let mut graph = MaterialGraph::new();
    let id = graph.add_node(MaterialNodeType::Color);
    assert!(graph.remove_node(id));
    assert_eq!(graph.node_count(), 0);
}

#[test]
fn test_material_graph_connect() {
    let mut graph = MaterialGraph::new();
    let id1 = graph.add_node(MaterialNodeType::Color);
    let id2 = graph.add_node(MaterialNodeType::Output);

    assert!(graph.connect(id1, "Color".to_string(), id2, "BaseColor".to_string()));
    assert_eq!(graph.connection_count(), 1);
}

#[test]
fn test_shader_generator() {
    let mut generator = ShaderGenerator::new();
    let graph = MaterialGraph::new();

    let code = generator.generate(&graph);
    assert!(code.contains("void material_shader()"));
}

#[test]
fn test_material_preview_creation() {
    let preview = MaterialPreview::new(512, 512);
    assert_eq!(preview.resolution(), (512, 512));
    assert!(preview.is_dirty());
}

#[test]
fn test_material_preview_render() {
    let mut preview = MaterialPreview::new(512, 512);
    let graph = MaterialGraph::new();

    preview.render(&graph);
    assert!(!preview.is_dirty());
}

#[test]
fn test_material_editor_creation() {
    let editor = MaterialEditor::new();
    assert_eq!(editor.graph().node_count(), 0);
}

#[test]
fn test_material_editor_add_node() {
    let mut editor = MaterialEditor::new();
    editor.add_node(MaterialNodeType::Color);
    assert_eq!(editor.graph().node_count(), 1);
}

#[test]
fn test_material_editor_remove_node() {
    let mut editor = MaterialEditor::new();
    let id = editor.add_node(MaterialNodeType::Color);
    assert!(editor.remove_node(id));
    assert_eq!(editor.graph().node_count(), 0);
}

#[test]
fn test_material_editor_connect() {
    let mut editor = MaterialEditor::new();
    let id1 = editor.add_node(MaterialNodeType::Color);
    let id2 = editor.add_node(MaterialNodeType::Output);

    assert!(editor.connect_nodes(id1, "Color".to_string(), id2, "BaseColor".to_string()));
}

#[test]
fn test_material_editor_compile() {
    let mut editor = MaterialEditor::new();
    editor.add_node(MaterialNodeType::Color);

    let code = editor.compile();
    assert!(code.contains("material_shader"));
}

#[test]
fn test_material_editor_preview_update() {
    let mut editor = MaterialEditor::new();
    editor.add_node(MaterialNodeType::Color);

    assert!(editor.preview().is_dirty());
    editor.update_preview();
    assert!(!editor.preview().is_dirty());
}
