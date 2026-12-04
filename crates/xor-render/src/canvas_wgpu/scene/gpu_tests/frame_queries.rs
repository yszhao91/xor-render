//! 取消编码命令不能永久耗尽异步 GPU 查询槽，也不能发布取消帧的计时。

use super::*;
mod upload_timeline;

#[test]
#[ignore = "真实 GPU：连续取消后查询槽恢复，只返回实际提交的帧号"]
fn cancelled_query_frames_retire_without_fake_samples_or_slot_leaks() {
    let (device, queue) = device(true);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    renderer.set_scene(&CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    });
    for _ in 0..8 {
        let (_, encoder) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
        drop(encoder);
        assert!(renderer.diagnostics().gpu_samples.is_empty());
    }
    let mut submitted = Vec::new();
    for _ in 0..5 {
        render_frame(&mut renderer, &device, &queue);
        submitted.extend(
            renderer
                .diagnostics()
                .gpu_samples
                .iter()
                .map(|sample| sample.frame_index),
        );
    }
    assert_eq!(submitted, vec![9, 10, 11, 12]);
    let coverage = renderer.diagnostics().gpu_timing_coverage;
    assert_eq!(coverage.cancelled_frames, 8);
    assert_eq!(coverage.slot_exhausted_frames, 0);
    assert_eq!(coverage.map_failed_frames + coverage.invalid_results, 0);
}
