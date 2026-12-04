//! COL06实际同帧Copy/独立文件读取/原账本与取消综合，不用CPU模拟填附件。
use super::*;
use crate::canvas_wgpu::{
    CanvasCaptureChannels, CanvasCaptureRequest, CanvasCapturedFrame, CanvasFrameCapture,
};
use crate::production::{SceneMsaaMode, TemporalAaMode};
use std::sync::Arc;
mod fixture;
mod lifetime;
mod oracle;
#[test]
#[ignore = "需要实际GPU；Root统一执行一次，缺设备不能跳过"]
fn professional_output_actual_capture_preserves_same_frame_aovs_and_lifetime() {
    let context = super::shared_surface::fixture::context(false);
    for (samples, taa) in [
        (SceneMsaaMode::Disabled, TemporalAaMode::Disabled),
        (SceneMsaaMode::Msaa4x, TemporalAaMode::Disabled),
        (SceneMsaaMode::Disabled, TemporalAaMode::Taa),
    ] {
        let mut renderer = fixture::renderer(&context, samples, taa);
        let channels = CanvasCaptureChannels::ALL;
        let data = fixture::capture(&context, &mut renderer, channels, |g| {
            let passes = g.passes();
            let pos = |p| passes.iter().position(|v| *v == p).unwrap();
            assert!(pos(ProductionPass::OutputCapture) > pos(ProductionPass::Tonemap));
            assert!(pos(ProductionPass::OutputCapture) > pos(ProductionPass::ScreenSurfaceResolve));
            assert_eq!(g.layout().copies.len(), 5);
            for c in &g.layout().copies {
                assert_eq!(c.rect, [3, 2, 37, 29]);
                assert_eq!(c.source_extent, [43, 35]);
            }
        });
        oracle::check(data, samples);
    }
    lifetime::check(&context);
}

mod scene_post;
