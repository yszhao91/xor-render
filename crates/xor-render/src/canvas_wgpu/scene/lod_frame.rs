//! 逐视图LOD的纯计划与获准执行桥；资产身份、实例身份和Shader布局共用实际Scene。
mod draw_count;
mod execution;
mod memory;
mod planning;
mod terrain;
#[cfg(test)]
mod tests;
mod validation;

use super::visibility::lod::{LodResourcePlan, LodViewHistoryPlan, LodViewParams};
use super::{mesh::SceneMesh, resources::PlannedSceneCapacityView};
use crate::canvas_wgpu::views::FrameViewsPlan;

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct LodFrameInputs<'a> {
    /// 同主图/Visibility/M1使用唯一解析目录，不再另做clip或全局camera推断。
    pub views: &'a FrameViewsPlan,
}

pub(in crate::canvas_wgpu) struct SceneLodPlan {
    replacement: Option<LodResourcePlan>,
    terrain_required: bool,
    params: Vec<(usize, LodViewParams)>,
    history_views: Option<LodViewHistoryPlan>,
    pub staging_bytes: u64,
}

pub(in crate::canvas_wgpu::scene) struct LodSceneView<'a> {
    pub mesh: &'a SceneMesh,
    pub capacities: PlannedSceneCapacityView,
    pub replace: bool,
    pub edges_share_tone: bool,
}

impl SceneLodPlan {
    pub(in crate::canvas_wgpu) fn needs_terrain_program(&self) -> bool {
        self.terrain_required
    }

    pub(in crate::canvas_wgpu::scene) fn hlod_catalog_lease<'a>(
        &'a self,
        current: &'a super::SceneRenderer,
    ) -> Option<&'a crate::canvas_wgpu::resource_budget::ResourceLease> {
        if self.params.is_empty() {
            return None;
        }
        self.replacement
            .as_ref()
            .map(|p| p.hlod_catalog_lease())
            .or_else(|| current.lod.as_ref().map(|p| p.hlod_catalog().1))
    }
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        !self.params.is_empty()
    }

    pub(in crate::canvas_wgpu::scene) fn graph_state(
        &self,
    ) -> crate::production::MeshLodGraphState {
        if self.params.is_empty() {
            crate::production::MeshLodGraphState::Disabled
        } else {
            crate::production::MeshLodGraphState::Render
        }
    }
}

impl super::SceneRenderer {
    /// 需求来自已获准的未来LOD视图；候选失败不覆盖现有程序。
    pub(in crate::canvas_wgpu::scene) fn stage_lod_program(
        &self,
        device: &wgpu::Device,
        required: bool,
    ) -> Option<super::visibility::lod::LodPipelines> {
        (required && self.lod_pipelines.is_none()).then(|| {
            super::visibility::lod::LodPipelines::new_with_mode(device, self.indirect_index_mode)
        })
    }

    pub(in crate::canvas_wgpu::scene) fn publish_lod_program(
        &mut self,
        candidate: Option<super::visibility::lod::LodPipelines>,
    ) {
        if let Some(candidate) = candidate {
            assert!(
                self.lod_pipelines.is_none(),
                "LOD候选只能安装到未准备的程序槽"
            );
            self.lod_pipelines = Some(candidate);
        }
    }
}
