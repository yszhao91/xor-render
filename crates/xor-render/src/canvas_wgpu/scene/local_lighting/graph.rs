//! 将实际预付票据转为图range描述；原Scene来源与camera只有原FrameViewsPlan。
use super::LightFramePlan;
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceLease, scene::SceneRenderer};
use crate::production::{
    LocalLightDirectoryGraphLayout, LocalLightDirectoryGraphRanges, LocalLightDirectoryGraphView,
    LocalLightGraphBuffer, LocalLightGraphRange,
};
use std::sync::Arc;

fn descriptor(lease: &ResourceLease) -> LocalLightGraphBuffer {
    LocalLightGraphBuffer {
        allocation_id: lease.id(),
        capacity_bytes: lease.bytes(),
    }
}
pub(super) fn layout(
    plan: &LightFramePlan,
) -> Result<Arc<LocalLightDirectoryGraphLayout>, CanvasRenderError> {
    let tickets = plan.allocations.as_ref().expect("图编译前持所有未来票据");
    let views = plan
        .views
        .iter()
        .zip(&tickets.views)
        .enumerate()
        .map(|(slot, (p, t))| {
            let directory = p.directory.map(|d| {
                let leases = t.directory.as_ref().expect("目录和独立资源同版");
                LocalLightDirectoryGraphRanges {
                    bitmap: LocalLightGraphRange {
                        offset: 0,
                        bytes: u64::from(d.header_first) * 4,
                    },
                    headers: LocalLightGraphRange {
                        offset: u64::from(d.header_first) * 4,
                        bytes: u64::from(d.cells) * 16,
                    },
                    word_ids: LocalLightGraphRange {
                        offset: u64::from(d.ids_first) * 4,
                        bytes: u64::from(d.ids_capacity) * 4,
                    },
                    scratch: descriptor(&leases[0]),
                    static_uniform: descriptor(&leases[1]),
                }
            });
            LocalLightDirectoryGraphView {
                output_slot: slot as u32,
                extent: [p.width, p.height],
                words: p.words,
                depth_slices: p.z_slices,
                lights: descriptor(&t.main[2]),
                mask: descriptor(&t.main[0]),
                params: descriptor(&t.main[1]),
                directory,
            }
        })
        .collect();
    LocalLightDirectoryGraphLayout::new(views)
        .map(Arc::new)
        .map_err(|_| CanvasRenderError::InvalidSceneLight {
            reason: "未来局部灯实际allocation及范围图预检失败",
        })
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_local_light_frame_graph(
        &self,
        plan: super::super::frame_graph_plan::SceneFrameGraphPlan,
        lights: &LightFramePlan,
    ) -> Result<super::super::frame_graph_plan::SceneFrameGraphPlan, CanvasRenderError> {
        use super::super::frame_graph_plan::SceneFrameGraphPlan;
        let graph = match plan {
            SceneFrameGraphPlan::NoRender => return Ok(SceneFrameGraphPlan::NoRender),
            SceneFrameGraphPlan::Reuse
                if self.graph.local_light_directory_layout() == lights.graph_layout() =>
            {
                return Ok(SceneFrameGraphPlan::Reuse);
            }
            SceneFrameGraphPlan::Reuse => Box::new(self.graph.clone()),
            SceneFrameGraphPlan::Replace(graph) => graph,
        };
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || graph.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        (*graph)
            .with_local_light_directory_resources(config, lights.graph_layout().clone())
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|e| CanvasRenderError::ProgramPreparationFailed {
                stage: "同版局部灯实际范围联合帧图",
                reason: e.to_string(),
            })
    }
}
