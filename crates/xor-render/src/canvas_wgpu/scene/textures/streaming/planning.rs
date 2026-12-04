//! 同一次未来几何/实际相机和已安装来源计划；不提前发布采样元数据。
use super::*;
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{
        CanvasRenderError, resource_budget::ResourceBudget, scene::mesh::SceneMesh,
        views::FrameViewsPlan,
    },
    production::MaterialTextureStreamingSettings,
};
pub(in crate::canvas_wgpu::scene) struct StreamingFrame<'a> {
    pub mesh: &'a SceneMesh,
    pub snapshot: &'a CanvasSceneSnapshot,
    pub views: &'a FrameViewsPlan,
    pub rebuild_geometry: bool,
    pub settings: MaterialTextureStreamingSettings,
    pub max_chunk: u64,
    pub available_padded_bytes: u64,
    pub available_staging_bytes: u64,
    pub replayed_bytes: u64,
}
pub(in crate::canvas_wgpu) struct TextureStreamingPlan {
    pub(super) new_candidate: Option<admission::CandidatePlan>,
    pub(super) chunk: Option<rows::RowChunk>,
    pub(super) geometry: Option<Arc<TextureStreamingGeometry>>,
    pub(super) stability: HashMap<String, (u32, u32)>,
    pub(super) targets: HashMap<String, u32>,
    pub(super) writes: Vec<TextureStreamingGraphWrite>,
    pub(super) stats: TextureStreamingStats,
}
impl TextureStreamingPlan {
    pub(in crate::canvas_wgpu) fn empty() -> Self {
        Self {
            new_candidate: None,
            chunk: None,
            geometry: None,
            stability: HashMap::new(),
            targets: HashMap::new(),
            writes: Vec::new(),
            stats: Default::default(),
        }
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.chunk.as_ref().map_or(0, |c| c.staging_bytes)
    }
    pub(in crate::canvas_wgpu) fn padded_copy_bytes(&self) -> u64 {
        self.chunk.as_ref().map_or(0, |c| c.padded_bytes)
    }
    pub(in crate::canvas_wgpu) fn graph_writes(
        &self,
    ) -> &[super::super::TextureStreamingGraphWrite] {
        &self.writes
    }
    pub(in crate::canvas_wgpu) fn stats(&self) -> TextureStreamingStats {
        self.stats
    }
}
impl super::super::TextureCache {
    pub(in crate::canvas_wgpu::scene) fn plan_streaming(
        &self,
        frame: StreamingFrame<'_>,
        budget: &ResourceBudget,
    ) -> Result<TextureStreamingPlan, CanvasRenderError> {
        let mut plan = TextureStreamingPlan::empty();
        if !frame.views.has_renderable_views() {
            return Ok(plan);
        }
        let state = &self.streaming;
        let geometry = match state.geometry.as_ref().filter(|_| !frame.rebuild_geometry) {
            Some(geometry) => geometry.clone(),
            None => Arc::new(TextureStreamingGeometry::from_mesh(
                frame.mesh,
                &state.sources,
            )),
        };
        let demands = geometry.demands(
            frame.mesh,
            frame.snapshot,
            frame.views,
            frame.settings.texels_per_pixel,
        );
        let (selected, selected_bytes, unsatisfied) =
            selection::select(&state.sources, &demands, frame.settings.soft_budget_bytes);
        plan.geometry = Some(geometry);
        plan.stats.soft_selected_bytes = selected_bytes;
        plan.stats.soft_budget_unsatisfied = unsatisfied;
        plan.stats.replayed_copy_bytes = frame.replayed_bytes;
        plan.stats.conservative_full_sources =
            demands.values().filter(|d| d.conservative).count() as u32;
        let mut keys = selected.keys().collect::<Vec<_>>();
        keys.sort_unstable();
        for key in keys {
            let source = &state.sources[key];
            let choice = &selected[key];
            let current = self
                .textures
                .get(key)
                .filter(|t| t.revision.value == source.asset.revision)
                .map(|t| t.revision.first_source_mip);
            let (first, stability) = selection::stable_target(
                current,
                choice.first,
                state.stability.get(key).copied(),
                frame.settings.downshift_delay_frames,
            );
            plan.stability.insert(key.clone(), stability);
            plan.targets.insert(key.clone(), first);
            let Some(tail) = source
                .tails
                .iter()
                .find(|t| t.revision.first_source_mip == first)
            else {
                return Err(CanvasRenderError::InvalidTextureResidency {
                    texture_key: key.clone(),
                    reason: "无mip过滤或保留尾无法由当前作者链满足",
                });
            };
            if choice.pinned && first != 0 {
                return Err(CanvasRenderError::InvalidTextureResidency {
                    texture_key: key.clone(),
                    reason: "无mip过滤的实际槽要求作者level0，Auto不能覆盖",
                });
            }
            if self
                .textures
                .get(key)
                .is_some_and(|t| t.revision == tail.revision)
                && state
                    .active_sources
                    .get(key)
                    .is_some_and(|s| Arc::ptr_eq(s, source))
            {
                continue;
            }
            plan.stats.queued_sources += 1;
            if plan.chunk.is_some() {
                continue;
            }
            let existing = state.candidates.get(key).filter(|c| {
                Arc::ptr_eq(&c.owner.source, source) && c.owner.texture.revision == tail.revision
            });
            let cursor = match existing {
                Some(c) => {
                    let Some(cursor) = c.observed_cursor() else {
                        continue;
                    };
                    if c.ready() {
                        continue;
                    }
                    cursor
                }
                None => Cursor::default(),
            };
            let Some(chunk) = rows::plan(
                key,
                source,
                tail,
                cursor,
                frame.available_padded_bytes,
                frame.available_staging_bytes,
                frame.max_chunk,
            )?
            else {
                plan.stats.upload_budget_blocked = true;
                continue;
            };
            let lease = if let Some(c) = existing {
                if cursor.plane == 0 {
                    c.owner.texture.lease.clone()
                } else {
                    c.owner.moments.as_ref().unwrap().planes[cursor.plane - 1]
                        .lease
                        .clone()
                }
            } else {
                let Some(candidate) = admission::admit(key, source, tail, budget)? else {
                    plan.stats.hard_budget_blocked = true;
                    continue;
                };
                let lease = candidate.leases[cursor.plane].clone();
                plan.new_candidate = Some(candidate);
                lease
            };
            let format = if cursor.plane == 0 {
                tail.revision.format
            } else {
                wgpu::TextureFormat::Rgba16Float
            };
            plan.writes.push(TextureStreamingGraphWrite {
                lease,
                extent: tail.revision.extent,
                mip_count: tail.revision.mip_count as u32,
                format,
            });
            plan.stats.new_padded_copy_bytes = chunk.padded_bytes;
            plan.chunk = Some(chunk);
        }
        Ok(plan)
    }
}
