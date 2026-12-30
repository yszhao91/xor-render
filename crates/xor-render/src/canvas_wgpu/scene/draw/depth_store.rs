//! HDR 主图结束时的深度寿命，按同帧真实消费者确定。
use super::{FrameTargets, SceneRenderer};
use crate::production::ProductionPass;

fn needs_depth(pass: &ProductionPass) -> bool {
    matches!(
        pass,
        ProductionPass::OpaqueSnapshot
            | ProductionPass::GlassForward
            | ProductionPass::HdrCoverageTransparent
            | ProductionPass::TemporalReactive
            | ProductionPass::ParticleDraw
            | ProductionPass::ParticleReactive
    )
}

impl SceneRenderer {
    /// 屏幕空间共享、显式读回及玻璃都要求原生深度保留。平铺设备可跳过无用写回。
    pub(super) fn hdr_depth_store(
        &self,
        targets: &FrameTargets,
        guide_depth: bool,
    ) -> wgpu::StoreOp {
        let keep = guide_depth
            || self.glass.active
            || self.graph.auxiliary_outputs_layout().shared_main_depth
            || targets
                .depth
                .texture()
                .usage()
                .contains(wgpu::TextureUsages::COPY_SRC)
            || self.graph.passes().iter().any(needs_depth)
            || (cfg!(debug_assertions) && std::env::var_os("XOR_RENDER_STORE_DEPTH").is_some());
        if keep {
            wgpu::StoreOp::Store
        } else {
            wgpu::StoreOp::Discard
        }
    }
}

#[test]
fn depth_consumers_keep_the_attachment() {
    use ProductionPass::*;
    for p in [
        OpaqueSnapshot,
        GlassForward,
        HdrCoverageTransparent,
        TemporalReactive,
        ParticleDraw,
        ParticleReactive,
    ] {
        assert!(needs_depth(&p));
    }
    assert!(![HdrForward, Tonemap].iter().any(needs_depth));
}
