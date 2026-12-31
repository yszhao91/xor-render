//! 完整联合图最后扩展；只有真实新顶点工作才新增Compute Pass。
use super::*;
use crate::production::frame_graph::{CompiledProductionGraph, ProductionGraphError};
use std::{collections::HashSet, sync::Arc};
impl SkinningGraphLayout {
    pub fn new(
        pages: Vec<SkinningGraphPage>,
        jobs: Vec<SkinningGraphJob>,
    ) -> Result<Self, ProductionGraphError> {
        let invalid = || ProductionGraphError::InvalidGraph("蒙皮实际范围/账本/角色无效".into());
        let mut slots = HashSet::new();
        for p in &pages {
            if !slots.insert(p.slot)
                || p.vertices.logical_bytes != p.rest.logical_bytes
                || p.vertices.logical_bytes % 72 != 0
                || p.positions.logical_bytes != p.vertices.logical_bytes / 72 * 16
            {
                return Err(invalid());
            }
            for b in [
                Some(p.rest),
                Some(p.vertices),
                Some(p.positions),
                p.previous,
            ]
            .into_iter()
            .flatten()
            {
                if b.ledger != SkinningGraphLedger::Geometry
                    || b.allocation_id == 0
                    || b.logical_bytes < 4
                    || b.logical_bytes % 4 != 0
                {
                    return Err(invalid());
                }
            }
            if p.previous
                .is_some_and(|b| b.logical_bytes != p.positions.logical_bytes)
                || p.vertices.allocation_id == p.rest.allocation_id
                || p.positions.allocation_id == p.vertices.allocation_id
                || p.positions.allocation_id == p.rest.allocation_id
                || p.previous.is_some_and(|b| {
                    [p.rest, p.vertices, p.positions]
                        .iter()
                        .any(|o| o.allocation_id == b.allocation_id)
                })
            {
                return Err(invalid());
            }
            if let Some(seed) = p.seed {
                if seed[0].logical_bytes != p.vertices.logical_bytes
                    || seed[1].logical_bytes != p.positions.logical_bytes
                    || seed
                        .iter()
                        .any(|b| b.ledger != SkinningGraphLedger::Geometry || b.allocation_id == 0)
                {
                    return Err(invalid());
                }
            }
        }
        for j in &jobs {
            if j.morph.is_some_and(|b| {
                b.ledger != SkinningGraphLedger::Geometry
                    || b.allocation_id == 0
                    || b.logical_bytes < 16
                    || b.logical_bytes % 4 != 0
            }) {
                return Err(invalid());
            }
            if !slots.contains(&j.page)
                || j.rows.logical_bytes % 64 != 0
                || j.palette.logical_bytes % 64 != 0
                || j.params.logical_bytes != 16
                || [j.rows, j.palette, j.params]
                    .iter()
                    .any(|b| b.ledger != SkinningGraphLedger::SceneTable || b.allocation_id == 0)
            {
                return Err(invalid());
            }
        }
        Ok(Self { pages, jobs })
    }
    pub fn pages(&self) -> &[SkinningGraphPage] {
        &self.pages
    }
    pub fn jobs(&self) -> &[SkinningGraphJob] {
        &self.jobs
    }
    pub fn enabled(&self) -> bool {
        !self.pages.is_empty()
    }
}
impl CompiledProductionGraph {
    pub fn skinning_layout(&self) -> &Arc<SkinningGraphLayout> {
        &self.skinning
    }
    pub fn with_skinning_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<SkinningGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        self.skinning = layout;
        self.recompile(config)
    }
}
