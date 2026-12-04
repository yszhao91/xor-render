//! M1与场景事务的窄桥；外层只能消费opaque计划，不读取mesh或GPU内部类型。
mod encoding;
pub(in crate::canvas_wgpu::scene) mod error;
mod graph;
mod planning;
mod stats;
#[cfg(test)]
mod tests;

use crate::{canvas_scene::CanvasDisplayStyle, canvas_wgpu::views::FrameViewsPlan};

/// 原生产请求经同一clipped规则形成slot/rect，不能建立第二套viewport映射。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct OcclusionFrameInputs<'a> {
    pub views: &'a FrameViewsPlan,
    pub extent: [u32; 2],
    pub display_style: CanvasDisplayStyle,
    /// 只借本次已获准的实际LOD视图计划，不以作者开关或旧目录推断消费者。
    pub lod: &'a super::SceneLodPlan,
}

/// 已获准的producer资源与未来目录号；失败Drop退预算，成功commit才发布版本。
pub(in crate::canvas_wgpu) struct SceneOcclusionPlan {
    producer: super::occlusion::OcclusionFramePlan,
    mesh_revision: u64,
    pub(in crate::canvas_wgpu::scene) consumer: super::occlusion_consumer::OcclusionConsumerPlan,
}

impl SceneOcclusionPlan {
    /// 外层仅借真实PSO成本，不泄露scene私有query计划及GPU目录。
    pub(in crate::canvas_wgpu) fn query_pipeline_count(&self) -> u32 {
        self.consumer.needed_pipelines()
    }
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        self.producer.has_render_work()
    }
}

impl super::SceneRenderer {
    /// 只借当前实际Scene shader/layout；无需求不进入GPU创建路径。
    pub(in crate::canvas_wgpu::scene) fn stage_occlusion_program(
        &self,
        device: &wgpu::Device,
        required: bool,
    ) -> Option<super::occlusion::OcclusionProgramStage> {
        if !required {
            return None;
        }
        self.occlusion.stage_new_program(
            device,
            super::occlusion::ScenePipelineInputs {
                shader: &self.pipelines.shader,
                scene_layout: &self.pipelines.uniform_layout,
            },
        )
    }

    pub(in crate::canvas_wgpu::scene) fn publish_occlusion_program(
        &mut self,
        candidate: Option<super::occlusion::OcclusionProgramStage>,
    ) {
        self.occlusion.publish_program(candidate);
    }
}
