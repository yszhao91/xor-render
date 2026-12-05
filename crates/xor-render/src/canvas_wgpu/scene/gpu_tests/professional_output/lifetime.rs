//! 取消不发布、SDR零AOV、原all-live一字节拒绝和最后owner准确退款。
use super::*;
pub(super) fn check(context: &Arc<xor_gpu::GpuContext>) {
    let mut renderer =
        fixture::renderer(context, SceneMsaaMode::Disabled, TemporalAaMode::Disabled);
    let budget = renderer.scene.target_budget.clone();
    let before = budget.used_bytes();
    let capture = fixture::plan(&renderer, context, CanvasCaptureChannels::ALL);
    let bytes = capture.logical_bytes();
    assert_eq!(budget.used_bytes(), before + bytes);
    drop(capture);
    assert_eq!(budget.used_bytes(), before);
    let hold = budget
        .reserve(budget.limit_bytes() - before - bytes + 1)
        .unwrap();
    let held = budget.used_bytes();
    let r = fixture::request(&renderer, CanvasCaptureChannels::ALL);
    assert!(renderer
        .plan_output_capture(
            context,
            CanvasCaptureRequest {
                view_id: r.id.clone(),
                rect: r.rect,
                target_extent: fixture::EXTENT,
                channels: CanvasCaptureChannels::ALL
            }
        )
        .is_err());
    assert_eq!(budget.used_bytes(), held);
    drop(hold);
    assert_eq!(budget.used_bytes(), before);
    let mut cancelled = fixture::plan(&renderer, context, CanvasCaptureChannels::ALL);
    let mut frame = context.create_frame_encoder(Some("COL06 cancelled actual frame"));
    renderer
        .render_output_capture(&mut frame, &[r], &mut cancelled)
        .unwrap();
    drop(frame);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    cancelled.read_async(move |r| {
        tx.send(matches!(
            r,
            Err(crate::canvas_wgpu::CanvasCaptureError::NotSubmitted)
        ))
        .unwrap();
    });
    assert!(rx.recv().unwrap());
    let data = fixture::capture(context, &mut renderer, CanvasCaptureChannels::SDR, |g| {
        assert_eq!(g.layout().copies.len(), 1);
        assert!(!g.passes().contains(&ProductionPass::ScreenSurface));
        assert!(!g.passes().contains(&ProductionPass::ScreenSurfaceResolve));
    });
    assert!(renderer.scene.targets.as_ref().unwrap().auxiliary.is_none());
    assert!(data
        .channel_bytes(CanvasCaptureChannels {
            depth: true,
            ..Default::default()
        })
        .is_none());
    let root = fixture::root();
    let existing = root.join("existing");
    std::fs::create_dir(&existing).unwrap();
    std::fs::write(existing.join("old"), b"preserve").unwrap();
    assert!(data.write_to_new_directory(&existing).is_err());
    assert_eq!(std::fs::read(existing.join("old")).unwrap(), b"preserve");
    drop(renderer);
    fixture::wait(context, None);
    assert_eq!(budget.used_bytes(), 0);
}
