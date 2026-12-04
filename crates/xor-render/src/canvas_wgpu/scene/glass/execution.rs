//! 唯一FrameGraph分派，不在图外重复复制或绘制背景。
use super::super::SceneRenderer;
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{WgpuCanvasTarget, uploads::FrameUploads, views::FrameViewsPlan},
    production::{ProductionPass, RenderWorkStats},
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn execute_glass_pass(
        &self,
        pass: ProductionPass,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
        style: CanvasDisplayStyle,
    ) -> RenderWorkStats {
        let targets = self.targets.as_ref().expect("玻璃来源已联合准入");
        match pass {
            ProductionPass::OpaqueSnapshot => {
                self.encode_glass_snapshot(target.device, target.encoder, uploads, targets)
            }
            ProductionPass::OpaquePyramid => {
                self.encode_glass_pyramid(target.device, target.encoder, uploads)
            }
            ProductionPass::GlassForward => {
                self.draw_glass(target.encoder, uploads, targets, views, style, false)
            }
            ProductionPass::HdrCoverageTransparent => {
                self.draw_glass(target.encoder, uploads, targets, views, style, true)
            }
            _ => unreachable!("仅玻璃四种已编译Pass"),
        }
    }
}
