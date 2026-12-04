//! 有界全屏作者pass只提供实际Owner投影，拓扑/危险关系仍由原RenderGraph。
use super::ComputeGraphResource;
use super::{CompiledProductionGraph, ProductionGraphError as E, ProductionPass as P};
mod steps;
use crate::{
    AccessMode as A, PassDesc, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType,
};
pub(crate) use steps::FullscreenGraphStep;
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FullscreenGraphLayout {
    pub buffers: Vec<(ComputeGraphResource, ComputeGraphResource)>,
    pub textures: Vec<ComputeGraphResource>,
    pub inputs: Vec<Vec<u64>>,
    pub targets: Vec<u64>,
    /// 与每pass一一对应的真实深度附件；空Vec表示所有pass无depth。
    pub depths: Vec<Option<u64>>,
    pub readback: Option<ComputeGraphResource>,
    pub copied: Vec<u64>,
    pub steps: Vec<FullscreenGraphStep>,
}
#[cfg_attr(
    not(any(test, feature = "wgpu-backend")),
    allow(
        dead_code,
        reason = "保留可无设备验证的全屏图编译核，执行消费者属于GPU后端"
    )
)]
impl CompiledProductionGraph {
    pub(crate) fn compile_fullscreen(mut layout: FullscreenGraphLayout) -> Result<Self, E> {
        if layout.depths.is_empty() {
            layout.depths.resize(layout.targets.len(), None);
        }
        let invalid = || E::InvalidGraph("全屏pass物理资源/访问目录不一致".into());
        if !layout.steps.is_empty()
            || layout.targets.is_empty()
            || layout.targets.len() > 64
            || layout.depths.len() != layout.targets.len()
            || layout.textures.len()
                != layout.targets.len() + layout.depths.iter().flatten().count()
            || layout.textures.len() > 64
            || layout.depths.iter().flatten().enumerate().any(|(i, id)| {
                layout.targets.contains(id)
                    || !layout.textures.iter().any(|t| t.id == *id)
                    || layout.depths.iter().flatten().take(i).any(|old| old == id)
            })
            || layout.inputs.len() != layout.targets.len()
            || layout
                .targets
                .iter()
                .enumerate()
                .any(|(i, id)| layout.targets[..i].contains(id))
            || !layout
                .targets
                .iter()
                .all(|id| layout.textures.iter().any(|t| t.id == *id))
            || layout.readback.is_some() != !layout.copied.is_empty()
        {
            return Err(invalid());
        }
        let mut graph = RenderGraph::new();
        let mut directory = std::collections::HashMap::new();
        for (r, kind) in layout
            .buffers
            .iter()
            .flat_map(|(b, u)| [(*b, ResourceType::Buffer), (*u, ResourceType::Buffer)])
            .chain(
                layout
                    .textures
                    .iter()
                    .map(|t| (*t, ResourceType::RenderTarget)),
            )
            .chain(layout.readback.map(|r| (r, ResourceType::Buffer)))
        {
            if r.bytes == 0 || directory.contains_key(&r.id) {
                return Err(invalid());
            }
            let id = graph.create_resource(ResourceDesc {
                id: ResourceId(0),
                name: format!("author_fullscreen_{}", r.id),
                resource_type: kind,
                width: None,
                height: None,
                size: Some(r.bytes),
                transient: false,
            });
            directory.insert(r.id, id);
        }
        for (i, ids) in layout.inputs.iter().enumerate() {
            for id in ids {
                if !directory.contains_key(id)
                    || *id == layout.targets[i]
                    || layout.buffers.iter().any(|(_, u)| u.id == *id)
                    || (layout.textures.iter().any(|t| t.id == *id)
                        && !layout.targets[..i].contains(id))
                {
                    return Err(invalid());
                }
            }
        }
        if layout.copied.iter().any(|id| !layout.targets.contains(id)) {
            return Err(invalid());
        }
        let mut mapped = Vec::new();
        let mut add = |kind, inputs, outputs| {
            let id = graph.add_pass(PassDesc {
                id: PassId(0),
                name: format!("{kind:?}"),
                inputs,
                outputs,
            });
            mapped.push((id, kind));
        };
        if !layout.buffers.is_empty() {
            add(
                FullscreenGraphStep::Upload,
                layout
                    .buffers
                    .iter()
                    .map(|(_, u)| (directory[&u.id], A::Read))
                    .collect(),
                layout
                    .buffers
                    .iter()
                    .map(|(b, _)| (directory[&b.id], A::Write))
                    .collect(),
            );
        }
        for i in 0..layout.targets.len() {
            add(
                FullscreenGraphStep::Draw(i as u8),
                layout.inputs[i]
                    .iter()
                    .map(|id| (directory[id], A::Read))
                    .collect(),
                std::iter::once(layout.targets[i])
                    .chain(layout.depths[i])
                    .map(|id| (directory[&id], A::Write))
                    .collect(),
            );
        }
        if let Some(r) = layout.readback {
            add(
                FullscreenGraphStep::Readback,
                layout
                    .copied
                    .iter()
                    .map(|id| (directory[id], A::Read))
                    .collect(),
                vec![(directory[&r.id], A::Write)],
            );
        }
        let passes = graph
            .topological_sort()
            .map_err(|e| E::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                mapped
                    .iter()
                    .find_map(|(a, b)| (*a == id).then_some(*b))
                    .ok_or(E::UnknownPass(id))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut result = super::empty::graph();
        result.passes = passes
            .iter()
            .map(|step: &FullscreenGraphStep| step.production_pass())
            .collect();
        layout.steps = passes;
        result.fullscreen = std::sync::Arc::new(layout);
        Ok(result)
    }
    pub(crate) fn fullscreen_layout(&self) -> &FullscreenGraphLayout {
        &self.fullscreen
    }
}

#[cfg(test)]
mod tests;
