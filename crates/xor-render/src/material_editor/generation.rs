//! 原所有者的generation职责；复用同一模型和执行合同。
use super::*;

/// 着色器代码生成器
pub struct ShaderGenerator {
    pub(super) code: String,
}

impl Default for ShaderGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl ShaderGenerator {
    pub fn new() -> Self {
        Self {
            code: String::new(),
        }
    }

    pub fn generate(&mut self, graph: &MaterialGraph) -> String {
        self.code.clear();
        self.code.push_str("// Generated shader code\n");
        self.code.push_str("void material_shader() {\n");

        for (id, node) in &graph.nodes {
            match node.node_type {
                MaterialNodeType::TextureSample => {
                    self.code
                        .push_str(&format!("    vec4 node_{} = texture(sampler, uv);\n", id));
                }
                MaterialNodeType::Color => {
                    self.code
                        .push_str(&format!("    vec4 node_{} = vec4(1.0);\n", id));
                }
                MaterialNodeType::Float => {
                    self.code
                        .push_str(&format!("    float node_{} = 1.0;\n", id));
                }
                MaterialNodeType::Add => {
                    self.code
                        .push_str(&format!("    float node_{} = a + b;\n", id));
                }
                MaterialNodeType::Multiply => {
                    self.code
                        .push_str(&format!("    float node_{} = a * b;\n", id));
                }
                MaterialNodeType::Output => {
                    self.code.push_str("    output_color = base_color;\n");
                }
                _ => {}
            }
        }

        self.code.push_str("}\n");
        self.code.clone()
    }

    pub fn code(&self) -> &str {
        &self.code
    }
}

/// 材质预览器
pub struct MaterialPreview {
    pub(super) resolution: (u32, u32),
    pub(super) dirty: bool,
}

impl MaterialPreview {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            resolution: (width, height),
            dirty: true,
        }
    }

    pub fn set_resolution(&mut self, width: u32, height: u32) {
        self.resolution = (width, height);
        self.dirty = true;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn render(&mut self, _graph: &MaterialGraph) {
        self.dirty = false;
    }

    pub fn resolution(&self) -> (u32, u32) {
        self.resolution
    }
}
