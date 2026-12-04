//! 图输入与预算校验；非法权重/身份在进入 RCMG 数组访问前拒绝。
use serde::{Deserialize, Serialize};

/// 有向边；cost 是调用场景自己的非负代价，不假设单位是米。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphEdge {
    pub from: usize,
    pub to: usize,
    pub cost: f32,
}

/// 显式资源上限；直接 Rust 调用可以选择符合其场景的预算。
#[derive(Debug, Clone, Copy)]
pub struct GraphLimits {
    pub nodes: usize,
    pub edges: usize,
}

impl Default for GraphLimits {
    fn default() -> Self {
        Self {
            nodes: 8192,
            edges: 65536,
        }
    }
}

/// 有向加权图；构建后不暴露可绕过验证的邻接状态。
#[derive(Debug, Clone)]
pub struct WeightedGraph {
    pub(super) graph: rcmg_game::graph::Graph,
}

/// 可行动的图输入错误；不可达属于正常结果，不使用错误表达。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    Budget,
    InvalidNode(usize),
    InvalidWeight(usize),
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Budget => f.write_str("图节点或边超过显式预算，或没有节点"),
            Self::InvalidNode(id) => write!(f, "图节点 {id} 不在当前节点范围内"),
            Self::InvalidWeight(index) => {
                write!(f, "边 {index} 的代价必须有限、非负且不使路径求和溢出")
            }
        }
    }
}

impl std::error::Error for GraphError {}

impl WeightedGraph {
    /// 按调用方预算构建；重复边与零权重合法，节点编号为 0..node_count。
    pub fn new(
        node_count: usize,
        edges: &[GraphEdge],
        limits: GraphLimits,
    ) -> Result<Self, GraphError> {
        if node_count == 0 || node_count > limits.nodes || edges.len() > limits.edges {
            return Err(GraphError::Budget);
        }
        // 最优路径不需要重复节点；给每条边分配足够余量，避免有限权重累计成 Infinity。
        let max_cost = f32::MAX / (node_count.max(2) as f32 * 2.0);
        for (index, edge) in edges.iter().enumerate() {
            for id in [edge.from, edge.to] {
                if id >= node_count {
                    return Err(GraphError::InvalidNode(id));
                }
            }
            if !edge.cost.is_finite() || edge.cost < 0.0 || edge.cost > max_cost {
                return Err(GraphError::InvalidWeight(index));
            }
        }
        let mut graph = rcmg_game::graph::Graph::new(node_count);
        for edge in edges {
            graph.add_edge(
                rcmg_game::graph::NodeId(edge.from),
                rcmg_game::graph::NodeId(edge.to),
                edge.cost,
            );
        }
        Ok(Self { graph })
    }

    /// 返回已验证图的节点数量。
    pub fn node_count(&self) -> usize {
        self.graph.nodes.len()
    }

    pub(super) fn validate_node(&self, id: usize) -> Result<(), GraphError> {
        if id < self.node_count() {
            Ok(())
        } else {
            Err(GraphError::InvalidNode(id))
        }
    }
}
