//! 成功联合准入后安装同版Count；实际producer完成Args以后才执行独立GPU阶段。
use super::{
    super::{SceneRenderer, draw_count::DrawCountSourceKind},
    SceneDrawCountPlan,
};
use crate::{
    canvas_wgpu::{WgpuCanvasTarget, uploads::FrameUploads},
    production::RenderWorkStats,
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_scene_draw_count(&mut self, plan: SceneDrawCountPlan) {
        self.draw_count_active_views = plan.active_views;
        if let Some(replacement) = plan.replacement {
            let source = plan
                .source_lease
                .as_ref()
                .expect("获准Count对应同次Args票据");
            match plan.source_kind.expect("实际Count来源") {
                DrawCountSourceKind::Visible => {
                    let owner = self
                        .visibility
                        .as_mut()
                        .and_then(|v| v.scene.as_mut())
                        .expect("Count联合提交之前安装真实Visibility");
                    assert!(owner.draw_count_args().1.same_allocation(source));
                    // 程序已经在业务提交前预热；安装资源不能再触发Shader创建。
                    let program = self
                        .draw_count_program_cache
                        .as_ref()
                        .expect("实际Count由同一Context授权")
                        .get_prepared();
                    owner.install_draw_count(program, replacement);
                }
                DrawCountSourceKind::Lod => {
                    let owner = self.lod.as_mut().expect("Count之前已安装同次LOD");
                    assert!(owner.draw_count_args().1.same_allocation(source));
                    let program = self
                        .draw_count_program_cache
                        .as_ref()
                        .expect("实际Count由同一Context授权")
                        .get_prepared();
                    owner.install_draw_count(program, replacement);
                }
            }
        }
    }

    pub(in crate::canvas_wgpu::scene) fn encode_draw_count(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        let count = if self.lod_enabled {
            self.lod.as_ref().and_then(|v| v.draw_count())
        } else {
            self.visibility
                .as_ref()
                .and_then(|v| v.scene.as_ref())
                .and_then(|v| v.draw_count())
        };
        let Some(count) = count else {
            return RenderWorkStats::default();
        };
        let mut work = RenderWorkStats::default();
        for (slot, active) in self.draw_count_active_views.iter().enumerate() {
            if *active {
                work += count.encode(
                    target.encoder,
                    uploads,
                    slot as u32,
                    Some(&mut self.gpu_timer),
                );
            }
        }
        work
    }
}
