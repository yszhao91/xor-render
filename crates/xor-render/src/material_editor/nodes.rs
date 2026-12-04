//! 原所有者的nodes职责；复用同一模型和执行合同。

/// 材质节点类型
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialNodeType {
    // 输入节点
    TextureSample,
    Color,
    Float,
    Vector,

    // 数学节点
    Add,
    Multiply,
    Lerp,
    Dot,

    // 混合节点
    Mix,
    Overlay,

    // 输出节点
    Output,
}

/// 材质节点引脚
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialPin {
    Color(String),
    Float(String),
    Vector(String),
    Texture(String),
}

impl MaterialPin {
    pub fn name(&self) -> &str {
        match self {
            MaterialPin::Color(n)
            | MaterialPin::Float(n)
            | MaterialPin::Vector(n)
            | MaterialPin::Texture(n) => n,
        }
    }
}

/// 材质节点
#[derive(Debug, Clone)]
pub struct MaterialNode {
    pub id: usize,
    pub node_type: MaterialNodeType,
    pub inputs: Vec<MaterialPin>,
    pub outputs: Vec<MaterialPin>,
    pub position: (f32, f32),
}

impl MaterialNode {
    pub fn new(id: usize, node_type: MaterialNodeType) -> Self {
        let (inputs, outputs) = Self::create_pins(&node_type);
        Self {
            id,
            node_type,
            inputs,
            outputs,
            position: (0.0, 0.0),
        }
    }

    pub(super) fn create_pins(
        node_type: &MaterialNodeType,
    ) -> (Vec<MaterialPin>, Vec<MaterialPin>) {
        match node_type {
            MaterialNodeType::TextureSample => (
                vec![
                    MaterialPin::Texture("Texture".to_string()),
                    MaterialPin::Vector("UV".to_string()),
                ],
                vec![MaterialPin::Color("Color".to_string())],
            ),
            MaterialNodeType::Color => (vec![], vec![MaterialPin::Color("Color".to_string())]),
            MaterialNodeType::Float => (vec![], vec![MaterialPin::Float("Value".to_string())]),
            MaterialNodeType::Vector => (vec![], vec![MaterialPin::Vector("Vector".to_string())]),
            MaterialNodeType::Add => (
                vec![
                    MaterialPin::Float("A".to_string()),
                    MaterialPin::Float("B".to_string()),
                ],
                vec![MaterialPin::Float("Result".to_string())],
            ),
            MaterialNodeType::Multiply => (
                vec![
                    MaterialPin::Float("A".to_string()),
                    MaterialPin::Float("B".to_string()),
                ],
                vec![MaterialPin::Float("Result".to_string())],
            ),
            MaterialNodeType::Lerp => (
                vec![
                    MaterialPin::Color("A".to_string()),
                    MaterialPin::Color("B".to_string()),
                    MaterialPin::Float("T".to_string()),
                ],
                vec![MaterialPin::Color("Result".to_string())],
            ),
            MaterialNodeType::Dot => (
                vec![
                    MaterialPin::Vector("A".to_string()),
                    MaterialPin::Vector("B".to_string()),
                ],
                vec![MaterialPin::Float("Result".to_string())],
            ),
            MaterialNodeType::Mix => (
                vec![
                    MaterialPin::Color("A".to_string()),
                    MaterialPin::Color("B".to_string()),
                    MaterialPin::Float("Factor".to_string()),
                ],
                vec![MaterialPin::Color("Result".to_string())],
            ),
            MaterialNodeType::Overlay => (
                vec![
                    MaterialPin::Color("Base".to_string()),
                    MaterialPin::Color("Blend".to_string()),
                ],
                vec![MaterialPin::Color("Result".to_string())],
            ),
            MaterialNodeType::Output => (
                vec![
                    MaterialPin::Color("BaseColor".to_string()),
                    MaterialPin::Float("Metallic".to_string()),
                    MaterialPin::Float("Roughness".to_string()),
                    MaterialPin::Vector("Normal".to_string()),
                ],
                vec![],
            ),
        }
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.position = (x, y);
    }
}

/// 材质连接
#[derive(Debug, Clone)]
pub struct MaterialConnection {
    pub from_node: usize,
    pub from_pin: String,
    pub to_node: usize,
    pub to_pin: String,
}
