use std::collections::HashMap;

/// 材质图
pub struct MaterialGraph {
    nodes: HashMap<usize, MaterialNode>,
    connections: Vec<MaterialConnection>,
    next_id: usize,
}

impl Default for MaterialGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl MaterialGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            connections: Vec::new(),
            next_id: 0,
        }
    }

    pub fn add_node(&mut self, node_type: MaterialNodeType) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let node = MaterialNode::new(id, node_type);
        self.nodes.insert(id, node);
        id
    }

    pub fn remove_node(&mut self, id: usize) -> bool {
        if self.nodes.remove(&id).is_some() {
            self.connections
                .retain(|c| c.from_node != id && c.to_node != id);
            true
        } else {
            false
        }
    }

    pub fn connect(
        &mut self,
        from_node: usize,
        from_pin: String,
        to_node: usize,
        to_pin: String,
    ) -> bool {
        if !self.nodes.contains_key(&from_node) || !self.nodes.contains_key(&to_node) {
            return false;
        }

        self.connections.push(MaterialConnection {
            from_node,
            from_pin,
            to_node,
            to_pin,
        });
        true
    }

    pub fn get_node(&self, id: usize) -> Option<&MaterialNode> {
        self.nodes.get(&id)
    }

    pub fn get_node_mut(&mut self, id: usize) -> Option<&mut MaterialNode> {
        self.nodes.get_mut(&id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn connection_count(&self) -> usize {
        self.connections.len()
    }
}

/// 材质编辑器
pub struct MaterialEditor {
    graph: MaterialGraph,
    generator: ShaderGenerator,
    preview: MaterialPreview,
}

impl Default for MaterialEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl MaterialEditor {
    pub fn new() -> Self {
        Self {
            graph: MaterialGraph::new(),
            generator: ShaderGenerator::new(),
            preview: MaterialPreview::new(512, 512),
        }
    }

    pub fn add_node(&mut self, node_type: MaterialNodeType) -> usize {
        self.preview.mark_dirty();
        self.graph.add_node(node_type)
    }

    pub fn remove_node(&mut self, id: usize) -> bool {
        if self.graph.remove_node(id) {
            self.preview.mark_dirty();
            true
        } else {
            false
        }
    }

    pub fn connect_nodes(
        &mut self,
        from: usize,
        from_pin: String,
        to: usize,
        to_pin: String,
    ) -> bool {
        if self.graph.connect(from, from_pin, to, to_pin) {
            self.preview.mark_dirty();
            true
        } else {
            false
        }
    }

    pub fn compile(&mut self) -> String {
        self.generator.generate(&self.graph)
    }

    pub fn update_preview(&mut self) {
        if self.preview.is_dirty() {
            self.preview.render(&self.graph);
        }
    }

    pub fn graph(&self) -> &MaterialGraph {
        &self.graph
    }

    pub fn preview(&self) -> &MaterialPreview {
        &self.preview
    }
}

#[cfg(test)]
mod tests;

#[path = "material_editor/nodes.rs"]
mod nodes;
pub use nodes::MaterialConnection;
pub use nodes::MaterialNode;
pub use nodes::MaterialNodeType;
pub use nodes::MaterialPin;
#[path = "material_editor/generation.rs"]
mod generation;
pub use generation::MaterialPreview;
pub use generation::ShaderGenerator;
