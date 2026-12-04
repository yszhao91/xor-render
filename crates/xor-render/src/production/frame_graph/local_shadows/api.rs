//! 严格实际描述与原联合DAG重接，局部影不丢已有AO/蒙皮/时域/玻璃。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
use std::{collections::HashSet, sync::Arc};
impl LocalShadowGraphLayout {
    /// 两Target Uniform和深度数组是三个不同owner；七caster在原Visibility域。
    pub fn new(
        depth: LocalShadowGraphTexture,
        lookup: LocalShadowGraphBuffer,
        raster: LocalShadowGraphBuffer,
        views: Vec<LocalShadowGraphView>,
        caster_buffers: Vec<fg::ShadowCasterGraphBuffer>,
    ) -> Result<Self, ProductionGraphError> {
        let fail =
            || ProductionGraphError::InvalidGraph("局部阴影实际深度/Uniform/caster目录无效".into());
        let expected = u64::from(depth.resolution)
            .checked_mul(u64::from(depth.resolution))
            .and_then(|n| n.checked_mul(4))
            .and_then(|n| n.checked_mul(u64::from(depth.layers)));
        if depth.allocation_id == 0
            || !(1..=48).contains(&depth.layers)
            || !matches!(depth.resolution, 128 | 256 | 512 | 1024)
            || Some(depth.logical_bytes) != expected
            || lookup.allocation_id == 0
            || raster.allocation_id == 0
            || depth.allocation_id == lookup.allocation_id
            || depth.allocation_id == raster.allocation_id
            || lookup.allocation_id == raster.allocation_id
            || lookup.stride < 3344
            || !lookup.stride.is_multiple_of(16)
            || Some(lookup.logical_bytes) != lookup.stride.checked_mul(16)
            || raster.stride < 80
            || !raster.stride.is_multiple_of(16)
            || Some(raster.logical_bytes) != raster.stride.checked_mul(u64::from(depth.layers))
            || views.is_empty()
            || views.len() > 16
        {
            return Err(fail());
        }
        let mut slots = HashSet::new();
        if views.iter().any(|v| {
            v.output_slot >= 16
                || !slots.insert(v.output_slot)
                || v.family_count > 8
                || u64::from(v.dynamic_offset) != u64::from(v.output_slot) * lookup.stride
                || u64::from(v.dynamic_offset)
                    .checked_add(3344)
                    .is_none_or(|end| end > lookup.logical_bytes)
        }) {
            return Err(fail());
        }
        if !caster_buffers.is_empty() {
            use fg::ShadowCasterGraphRole::*;
            let roles = [
                Params, Catalog, ScanStages, Scratch, Visible, Indirect, Bases,
            ];
            let mut ids = HashSet::new();
            let mut found = HashSet::new();
            if caster_buffers.len() != 7
                || caster_buffers.iter().any(|b| {
                    b.allocation_id == 0
                        || b.logical_bytes == 0
                        || !ids.insert(b.allocation_id)
                        || !found.insert(b.role)
                })
                || roles.iter().any(|r| !found.contains(r))
            {
                return Err(fail());
            }
        }
        Ok(Self {
            depth: Some(depth),
            lookup: Some(lookup),
            raster: Some(raster),
            views,
            caster_buffers,
        })
    }
    pub fn enabled(&self) -> bool {
        self.depth.is_some()
    }
    pub fn depth(&self) -> Option<LocalShadowGraphTexture> {
        self.depth
    }
    pub fn lookup(&self) -> Option<LocalShadowGraphBuffer> {
        self.lookup
    }
    pub fn raster(&self) -> Option<LocalShadowGraphBuffer> {
        self.raster
    }
    pub fn views(&self) -> &[LocalShadowGraphView] {
        &self.views
    }
    pub fn caster_buffers(&self) -> &[fg::ShadowCasterGraphBuffer] {
        &self.caster_buffers
    }
}
impl CompiledProductionGraph {
    /// 最后按真实资源重建联合图；默认空目录不新增Pass或读者。
    pub fn with_local_shadow_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<LocalShadowGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "局部阴影不能改变主图采样数".into(),
            ));
        }
        if !layout.enabled() && !self.local_shadows.enabled() {
            return Ok(self);
        }
        let (g, m) = fg::assembly::scene::build_with_local_light_directory_resources(
            config,
            self.environment,
            self.environment_batch.as_ref(),
            self.occlusion,
            self.mesh_lod,
            &self.geometry_pages,
            &self.shadow_families,
            &self.materials,
            &self.shadow_casters,
            &self.shadow_csm,
            &self.draw_count,
            &self.auxiliary_outputs,
            &self.temporal,
            &self.temporal_color,
            self.temporal_color_sources,
            &self.local_light_directory,
        );
        let (g, m) = fg::glass::extend_for_screen_ao(g, m, &self.glass, self.glass_sources)?;
        let (g, m) = fg::sheen::extend(g, m, &self.sheen)?;
        let (g, m) = fg::skinning::extend_for_screen_ao(g, m, &self.skinning)?;
        let (g, m) = fg::screen_ao::extend_for_local_shadows(
            g,
            m,
            &self.screen_ao,
            &self.auxiliary_outputs,
        )?;
        let (g, m) = super::access::extend(g, m, &layout, &self.materials)?;
        self.passes = g
            .topological_sort()
            .map_err(|e| ProductionGraphError::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                m.iter()
                    .find_map(|(i, k)| (*i == id).then_some(*k))
                    .ok_or(ProductionGraphError::UnknownPass(id))
            })
            .collect::<Result<_, _>>()?;
        self.local_shadows = layout;
        Ok(self)
    }
    pub fn local_shadow_layout(&self) -> &Arc<LocalShadowGraphLayout> {
        &self.local_shadows
    }
}
