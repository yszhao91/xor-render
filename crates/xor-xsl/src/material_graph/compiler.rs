//! 冷编译入口：先验证整张作者图，再提取可达拓扑，不在热帧计算像素。
use super::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use xor_base::{XorError, XorResult};
mod height_blend;
mod terrain;
mod topology;
pub(crate) mod typing;

/// 同不可变作者源的弱memo；原Ready/mesh仍拥有真实Arc，memo不延长旧owner寿命。
pub fn shared_material_graph_program(
    source: std::sync::Arc<MaterialGraph>,
) -> XorResult<std::sync::Arc<CompiledMaterialGraph>> {
    let mut memo = source.compiled.lock().unwrap_or_else(|e| e.into_inner());
    let cached = memo.upgrade();
    if let Some(cached) = cached
        && std::sync::Arc::ptr_eq(cached.author_graph(), &source)
    {
        return Ok(cached);
    }
    let compiled = std::sync::Arc::new(compile_shared_material_graph(
        source.clone(),
        MaterialGraphLimits::default(),
    )?);
    *memo = std::sync::Arc::downgrade(&compiled);
    Ok(compiled)
}

/// 编译类型化、无环、有限的作者表面图，调用者不得绕过该入口构造GPU IR。
pub fn compile_material_graph(
    graph: &MaterialGraph,
    limits: MaterialGraphLimits,
) -> XorResult<CompiledMaterialGraph> {
    preflight(graph, limits)?;
    compile_shared_material_graph(std::sync::Arc::new(graph.clone()), limits)
}

/// 生产冷编译共享同一作者Arc，避免Ready/Scene/Runtime各复制整张节点图。
pub fn compile_shared_material_graph(
    source: std::sync::Arc<MaterialGraph>,
    limits: MaterialGraphLimits,
) -> XorResult<CompiledMaterialGraph> {
    let graph = source.as_ref();
    preflight(graph, limits)?;
    let nodes = graph.nodes.len();
    // 每节点1024B涵盖作者/索引/队列/类型/IR/摘要临时目录，原1GiB限额只可收紧。
    let working = u64::try_from(nodes)
        .ok()
        .and_then(|n| n.checked_mul(1024))
        .ok_or_else(|| error("图目录工作容量溢出"))?;
    if nodes > limits.max_nodes.min(256) || working > limits.max_working_bytes.min(1 << 30) {
        return Err(error("节点数或图目录工作容量超过首用边界"));
    }
    let mut directory = BTreeMap::new();
    for node in &graph.nodes {
        if directory.insert(node.id, node).is_some() {
            return Err(error("作者节点ID重复"));
        }
        match &node.operation {
            MaterialGraphOperation::Constant { value } if !value.finite() => {
                return Err(error("常量必须有限"));
            }
            MaterialGraphOperation::Uv { tex_coord } if *tex_coord > 1 => {
                return Err(error("UV仅支持0/1"));
            }
            MaterialGraphOperation::Swizzle { components, .. }
                if components.is_empty() || components.len() > 4 =>
            {
                return Err(error("Swizzle通道数必须1–4"));
            }
            MaterialGraphOperation::Sample { .. } => (),
            operation if operation.terrain_texture_slot().is_some() => {
                let slot = operation
                    .terrain_texture_slot()
                    .expect("同一操作条件已检查");
                let gutter_fraction = match operation {
                    MaterialGraphOperation::TerrainSample {
                        gutter_fraction, ..
                    }
                    | MaterialGraphOperation::TerrainArmSample {
                        gutter_fraction, ..
                    } => gutter_fraction,
                    _ => unreachable!("固定三层atlas操作"),
                };
                if !matches!(
                    slot,
                    MaterialGraphTextureSlot::BaseColor
                        | MaterialGraphTextureSlot::Normal
                        | MaterialGraphTextureSlot::MetallicRoughness
                ) || !gutter_fraction.is_finite()
                    || !(0.015625..=0.125).contains(gutter_fraction)
                {
                    return Err(error(
                        "地表atlas只能使用基础PBR三槽，边框比例必须在[1/64,1/8]",
                    ));
                }
            }
            _ => (),
        }
    }
    let budget = super::sampling::SampleBudget::count(
        graph.nodes.iter().map(|n| &n.operation),
        graph.terrain_sampling,
    );
    if !budget.accepts(0, limits.max_samples) {
        return Err(error("Sample数超过首用边界"));
    }
    let (order, types) = topology::validate(&directory, limits.max_depth.min(64))?;
    terrain::validate(graph)?;
    height_blend::validate(graph)?;
    typing::outputs(&graph.outputs, &types)?;
    let mut reachable = BTreeSet::new();
    let mut pending = outputs(&graph.outputs).flatten().collect::<Vec<_>>();
    while let Some(id) = pending.pop() {
        if reachable.insert(id) {
            pending.extend(directory[&id].operation.references());
        }
    }
    let mut remap = BTreeMap::new();
    let mut instructions = Vec::with_capacity(reachable.len());
    let mut texture_mask = 0u16;
    let mut uses_uv1 = false;
    for id in order.into_iter().filter(|id| reachable.contains(id)) {
        let operation = directory[&id].operation.remap(&remap);
        if let MaterialGraphOperation::Sample { slot, .. } = &operation {
            texture_mask |= 1u16 << slot.ordinal();
        }
        if let Some(slot) = operation.terrain_texture_slot() {
            texture_mask |= 1u16 << slot.ordinal();
        }
        uses_uv1 |= matches!(operation, MaterialGraphOperation::Uv { tex_coord: 1 });
        remap.insert(id, instructions.len() as u32);
        instructions.push(MaterialGraphInstruction {
            source_node: id,
            value_type: types[&id],
            operation,
        });
    }
    let outputs = graph.outputs.remap(|id| remap[&id]);
    // 作者ID不属于执行含义；摘要只包含同拓扑实际operation/type/output。
    let executable = instructions
        .iter()
        .map(|i| (&i.value_type, &i.operation))
        .collect::<Vec<_>>();
    let encoded = serde_json::to_vec(&(executable, &outputs))
        .map_err(|e| error(&format!("编译IR摘要编码失败: {e}")))?;
    let mut digest = Sha256::new();
    digest.update(b"xor-material-dag-ir-1");
    if graph.terrain_sampling.is_stochastic() {
        digest.update(b"/terrain-stochastic-v1");
    }
    digest.update(&encoded);
    let logical_bytes = (instructions.len() as u64)
        .checked_mul(std::mem::size_of::<MaterialGraphInstruction>() as u64)
        .and_then(|n| {
            n.checked_add(
                instructions
                    .iter()
                    .map(|i| match &i.operation {
                        MaterialGraphOperation::Swizzle { components, .. } => {
                            components.len() as u64
                        }
                        _ => 0,
                    })
                    .sum::<u64>(),
            )
        })
        .and_then(|n| n.checked_add(std::mem::size_of::<CompiledMaterialGraph>() as u64))
        .ok_or_else(|| error("编译IR容量溢出"))?;
    Ok(CompiledMaterialGraph {
        source,
        instructions,
        outputs,
        texture_mask,
        uses_uv1,
        digest: digest.finalize().into(),
        logical_bytes,
    })
}

pub(super) fn outputs(output: &MaterialGraphSurfaceOutput) -> impl Iterator<Item = Option<u32>> {
    output.nodes().map(|(_, node)| node)
}
pub(super) fn error(message: &str) -> XorError {
    XorError::message(format!("作者材质图: {message}"))
}

pub(super) fn preflight(graph: &MaterialGraph, limits: MaterialGraphLimits) -> XorResult<()> {
    let working = u64::try_from(graph.nodes.len())
        .ok()
        .and_then(|n| n.checked_mul(1024));
    if graph.nodes.len() > limits.max_nodes.min(256)
        || working.is_none_or(|n| n > limits.max_working_bytes.min(1 << 30))
        || graph.nodes.iter().any(|node| {
            matches!(&node.operation,
            MaterialGraphOperation::Swizzle { components,.. } if components.len()>4)
        })
    {
        return Err(error("图形状或工作容量超额"));
    }
    Ok(())
}
