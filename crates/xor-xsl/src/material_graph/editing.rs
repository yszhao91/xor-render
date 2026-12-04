//! 同一typed作者编辑协议；候选编译成功后才替换，GUI/CLI不另建状态权威。
use super::*;
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

/// 可连接的固定端口；端口和实际operation不匹配时明确拒绝。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialGraphInputPort {
    A,
    B,
    Factor,
    Value,
    Minimum,
    Maximum,
    Input,
    Uv,
    Slope,
    Height,
    MacroScale,
    ScalesM,
    Strengths,
    Weights,
    MetersPerTile,
    ArmLayer0,
    ArmLayer1,
    ArmLayer2,
    Strength,
    Transition,
    Mask,
    Accept,
    Reject,
}

/// 原Operation/Inspector共享的强类型节点操作；Replace供代码作者导入整图。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "edit", rename_all = "snake_case", deny_unknown_fields)]
pub enum MaterialGraphEdit {
    Inherit,
    Disable,
    Replace {
        graph: MaterialGraph,
    },
    AddNode {
        node: MaterialGraphNode,
    },
    SetNode {
        node: MaterialGraphNode,
    },
    RemoveNode {
        id: u32,
    },
    SetConstant {
        id: u32,
        value: MaterialGraphValue,
    },
    Connect {
        node: u32,
        port: MaterialGraphInputPort,
        source: u32,
    },
    SetOutput {
        output: MaterialGraphOutput,
        source: Option<u32>,
    },
}
impl MaterialGraphEdit {
    /// 编辑与完整图校验组成一个事务，错误不修改原作者来源。
    pub fn apply_to(&self, target: &mut Option<MaterialGraphOverride>) -> XorResult<()> {
        if let Self::Replace { graph } = self {
            super::compiler::preflight(graph, MaterialGraphLimits::default())?;
        }
        let mut candidate = target.clone();
        match self {
            Self::Inherit => candidate = None,
            Self::Disable => candidate = Some(MaterialGraphOverride::Disabled),
            Self::Replace { graph } => {
                candidate = Some(MaterialGraphOverride::Graph(std::sync::Arc::new(
                    graph.clone(),
                )))
            }
            edit => {
                let mut graph = match candidate.take() {
                    Some(MaterialGraphOverride::Graph(graph)) => graph,
                    _ => std::sync::Arc::new(MaterialGraph::default()),
                };
                mutate(std::sync::Arc::make_mut(&mut graph), edit)?;
                candidate = Some(MaterialGraphOverride::Graph(graph));
            }
        }
        if let Some(MaterialGraphOverride::Graph(graph)) = &candidate {
            compile_shared_material_graph(graph.clone(), MaterialGraphLimits::default())?;
        }
        *target = candidate;
        Ok(())
    }
}

fn mutate(graph: &mut MaterialGraph, edit: &MaterialGraphEdit) -> XorResult<()> {
    let missing = || XorError::message("作者材质图节点不存在");
    match edit {
        MaterialGraphEdit::AddNode { node } => {
            if graph.nodes.iter().any(|old| old.id == node.id) {
                return Err(XorError::message("作者材质图节点ID重复"));
            }
            if graph.nodes.len() >= 256 {
                return Err(XorError::message("作者材质图节点数超过首用边界"));
            }
            graph.nodes.push(node.clone());
        }
        MaterialGraphEdit::SetNode { node } => {
            *graph
                .nodes
                .iter_mut()
                .find(|n| n.id == node.id)
                .ok_or_else(missing)? = node.clone()
        }
        MaterialGraphEdit::RemoveNode { id } => {
            let index = graph
                .nodes
                .iter()
                .position(|n| n.id == *id)
                .ok_or_else(missing)?;
            // 保留连接的删点会由完整编译拒绝，不能静默改其它节点或输出。
            graph.nodes.remove(index);
        }
        MaterialGraphEdit::SetConstant { id, value } => {
            let node = graph
                .nodes
                .iter_mut()
                .find(|n| n.id == *id)
                .ok_or_else(missing)?;
            if !matches!(node.operation, MaterialGraphOperation::Constant { .. }) {
                return Err(XorError::message("选中节点不是常量"));
            }
            node.operation = MaterialGraphOperation::Constant { value: *value };
        }
        MaterialGraphEdit::Connect { node, port, source } => {
            let node = graph
                .nodes
                .iter_mut()
                .find(|n| n.id == *node)
                .ok_or_else(missing)?;
            connect(&mut node.operation, *port, *source)?;
        }
        MaterialGraphEdit::SetOutput { output, source } => {
            let field = graph.outputs.node_mut(*output);
            *field = *source;
        }
        _ => return Err(XorError::message("该编辑不是节点操作")),
    }
    Ok(())
}

fn connect(
    op: &mut MaterialGraphOperation,
    port: MaterialGraphInputPort,
    source: u32,
) -> XorResult<()> {
    use MaterialGraphInputPort as P;
    use MaterialGraphOperation as O;
    let field = match (op, port) {
        (O::TerrainColorVariation { color, .. }, P::Input) => color,
        (O::TerrainColorVariation { scales_m, .. }, P::ScalesM) => scales_m,
        (O::TerrainColorVariation { strengths, .. }, P::Strengths) => strengths,
        (O::TerrainWeights { slope, .. }, P::Slope) => slope,
        (O::TerrainWeights { height, .. }, P::Height) => height,
        (O::TerrainWeights { macro_scale, .. }, P::MacroScale) => macro_scale,
        (
            O::TerrainSample { weights, .. }
            | O::TerrainHeightWeights { weights, .. }
            | O::TerrainArmBlend { weights, .. },
            P::Weights,
        ) => weights,
        (O::TerrainHeightWeights { strength, .. }, P::Strength) => strength,
        (O::TerrainHeightWeights { transition, .. }, P::Transition) => transition,
        (
            O::TerrainHeightWeights { arm_samples, .. } | O::TerrainArmBlend { arm_samples, .. },
            P::ArmLayer0,
        ) => &mut arm_samples[0],
        (
            O::TerrainHeightWeights { arm_samples, .. } | O::TerrainArmBlend { arm_samples, .. },
            P::ArmLayer1,
        ) => &mut arm_samples[1],
        (
            O::TerrainHeightWeights { arm_samples, .. } | O::TerrainArmBlend { arm_samples, .. },
            P::ArmLayer2,
        ) => &mut arm_samples[2],
        (
            O::TerrainSample {
                meters_per_tile, ..
            }
            | O::TerrainArmSample {
                meters_per_tile, ..
            },
            P::MetersPerTile,
        ) => meters_per_tile,
        (
            O::Add { a, .. }
            | O::Subtract { a, .. }
            | O::Multiply { a, .. }
            | O::Mix { a, .. }
            | O::Divide { a, .. }
            | O::Dot { a, .. }
            | O::CompareMask { a, .. },
            P::A,
        ) => a,
        (
            O::Add { b, .. }
            | O::Subtract { b, .. }
            | O::Multiply { b, .. }
            | O::Mix { b, .. }
            | O::Divide { b, .. }
            | O::Dot { b, .. }
            | O::CompareMask { b, .. },
            P::B,
        ) => b,
        (O::Mix { factor, .. }, P::Factor) => factor,
        (O::Clamp { value, .. }, P::Value) => value,
        (O::Clamp { minimum, .. }, P::Minimum) => minimum,
        (O::Clamp { maximum, .. }, P::Maximum) => maximum,
        (O::Swizzle { input, .. } | O::Splat { input, .. } | O::Math { input, .. }, P::Input) => {
            input
        }
        (O::Select { mask, .. }, P::Mask) => mask,
        (O::Select { accept, .. }, P::Accept) => accept,
        (O::Select { reject, .. }, P::Reject) => reject,
        (O::Sample { uv, .. }, P::Uv) => {
            *uv = Some(source);
            return Ok(());
        }
        _ => return Err(XorError::message("节点没有该类型的输入端口")),
    };
    *field = source;
    Ok(())
}
