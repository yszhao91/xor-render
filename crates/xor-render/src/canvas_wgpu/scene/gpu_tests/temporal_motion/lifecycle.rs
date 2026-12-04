//! 正确提交次序、取消未晋升、切换视图及最后owner退出；不支持逆序提交同renderer。
use super::*;
use crate::canvas_wgpu::scene::temporal::TemporalBindingsSnapshot;
use xor_gpu::GpuContext;

#[test]
#[ignore = "真实GPU：last submitted/取消/多renderer整帧拒绝、独立previous票据与最终退款"]
fn production_temporal_motion_submission_cancel_and_owner_versions_are_atomic() {
    let context = super::super::shared_surface::fixture::context(false);
    let (scene, assets) = fixture::scene();
    let mut renderer = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(SceneMsaaMode::Disabled, 0),
    );
    let mut requests = fixture::requests();
    let ledgers = owners::Ledgers::new(&renderer);
    let first = draw(&mut renderer, &context, &requests, "e68-life-first");
    oracle::validity(&first, false);
    let steady = draw(&mut renderer, &context, &requests, "e68-life-steady");
    oracle::displacement(&steady, &requests, [0.0; 2]);
    let old = owners::inputs(&renderer);
    // A和B均先encode，A先提交；B必须在submit Prelude读取真正A，而非encode时S。
    fixture::translate(&mut renderer, [0.125, 0.0625, 0.0]);
    let a = capture::encode(&mut renderer, &context, &requests).unwrap();
    let ia = owners::inputs(&renderer);
    let scene_a = renderer.scene_snapshot.clone();
    fixture::translate(&mut renderer, [0.125, 0.0625, 0.0]);
    let b = capture::encode(&mut renderer, &context, &requests).unwrap();
    let ib = owners::inputs(&renderer);
    owners::different(&old, &ia);
    owners::different(&ia, &ib);
    let a = capture::submit(a, &context, "e68-life-held-a");
    let b = capture::submit(b, &context, "e68-life-held-b");
    oracle::displacement(&a, &requests, [0.125, 0.0625]);
    oracle::displacement(&b, &requests, [0.125, 0.0625]);
    assert!(a.submission < b.submission);
    assert_eq!(
        renderer.scene.temporal_submitted_sequence(),
        Some(b.submission)
    );
    let reference_a = fixture::reference(
        &context,
        &scene_a,
        &assets,
        SceneMsaaMode::Disabled,
        &requests,
        "e68-life-held-a-reference",
    );
    capture::equal_surface(&a, &reference_a);
    let reference = fixture::reference(
        &context,
        &renderer.scene_snapshot,
        &assets,
        SceneMsaaMode::Disabled,
        &requests,
        "e68-life-held-b-reference",
    );
    capture::equal_surface(&b, &reference);
    drop((old, ia, ib));
    // 同样先encode两帧，但取消A；B必须读取上次成功S，且保留A+B的实际上传replay。
    fixture::translate(&mut renderer, [0.125, 0.0625, 0.0]);
    let cancelled = capture::encode(&mut renderer, &context, &requests).unwrap();
    // A取消后ordinary pending仍保其纯读者；显式observer核NoRender不新建/丢失当前owner。
    let cancelled_inputs = owners::inputs(&renderer);
    fixture::translate(&mut renderer, [0.125, 0.0625, 0.0]);
    let kept = capture::encode(&mut renderer, &context, &requests).unwrap();
    let before = renderer.scene.temporal_submitted_sequence();
    drop(cancelled);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), before);
    let kept = capture::submit(kept, &context, "e68-life-cancel-a-kept-b");
    oracle::displacement(&kept, &requests, [0.25, 0.125]);
    let reference = fixture::reference(
        &context,
        &renderer.scene_snapshot,
        &assets,
        SceneMsaaMode::Disabled,
        &requests,
        "e68-life-cancel-reference",
    );
    capture::equal_surface(&kept, &reference);
    no_render(
        &mut renderer,
        &context,
        &requests,
        &ledgers,
        cancelled_inputs,
    );
    view_changes(&mut renderer, &context, &mut requests);
    super::protocol::atomic_failure(&mut renderer, &context, &requests, &scene, &assets);
    super::protocol::gates(&context, &scene, &assets, &requests);
    // 丢弃唯一尚未提交帧后恢复，不借取消候选当baseline。
    let cancelled = capture::encode(&mut renderer, &context, &requests).unwrap();
    let before = renderer.scene.temporal_submitted_sequence();
    drop(cancelled);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), before);
    let recovered = draw(
        &mut renderer,
        &context,
        &requests,
        "e68-life-recovery-first",
    );
    oracle::validity(&recovered, false);
    let stable = draw(
        &mut renderer,
        &context,
        &requests,
        "e68-life-recovery-steady",
    );
    oracle::displacement(&stable, &requests, [0.0; 2]);
    // 真正旧命令与temporal participant保留资源；renderer drop不等于GPU消费者完成。
    let pending = capture::encode(&mut renderer, &context, &requests).unwrap();
    drop(renderer);
    ledgers.save("e68-life-renderer-dropped-pending-held");
    ledgers.held();
    let after_drop = capture::submit(pending, &context, "e68-life-renderer-dropped-submit");
    oracle::displacement(&after_drop, &requests, [0.0; 2]);
    super::super::target_budget::support::wait(context.device());
    ledgers.save("e68-life-final-ledgers");
    ledgers.zero();
}
fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> capture::Capture {
    capture::submit(
        capture::encode(renderer, context, requests).unwrap(),
        context,
        label,
    )
}
fn no_render(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    ledgers: &owners::Ledgers,
    cancelled_inputs: TemporalBindingsSnapshot,
) {
    let sequence = renderer.scene.temporal_submitted_sequence();
    let work = renderer.diagnostics().work;
    let frame_index = renderer.diagnostics().frame_index;
    let inputs = owners::inputs(renderer);
    let fees = ledgers.used();
    let empty = draw(renderer, context, &[], "e68-life-no-render");
    assert!(empty.metadata.is_empty() && empty.raw.iter().all(Vec::is_empty));
    assert_eq!(renderer.scene.temporal_submitted_sequence(), sequence);
    assert_eq!(renderer.diagnostics().frame_index, frame_index);
    assert_eq!(
        renderer.diagnostics().work,
        work,
        "NoRender保留最近真正Render诊断"
    );
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    let after = owners::inputs(renderer);
    assert_eq!(inputs.previous_input(), after.previous_input());
    assert_eq!(inputs.view_uniform(), after.view_uniform());
    assert_eq!(fees, ledgers.used());
    // begin已退休A的pending纯读者；最后observer退出才精确退A input/Uniform费用。
    let retired_bytes = [
        cancelled_inputs.previous_input().size(),
        cancelled_inputs.view_uniform().size(),
    ];
    owners::different(&cancelled_inputs, &after);
    drop(cancelled_inputs);
    let mut retired_fees = fees;
    retired_fees[2] -= retired_bytes[0];
    retired_fees[5] -= retired_bytes[1];
    assert_eq!(
        retired_fees,
        ledgers.used(),
        "只应退A两个实际配对分配，其他账本保持"
    );
    drop((inputs, after));
    let resumed = draw(renderer, context, requests, "e68-life-no-render-resume");
    oracle::displacement(&resumed, requests, [0.0; 2]);
}
fn view_changes(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &mut [RenderCanvasRequest],
) {
    // 仅改变slot序列，逻辑ID与原crop范围不变，不制造atlas平移速度。
    requests.reverse();
    let reordered = draw(renderer, context, requests, "e68-life-view-reorder");
    oracle::displacement(&reordered, requests, [0.0; 2]);
    // union仍含另一view的motion时，不能复活本view上一帧未请求的历史。
    let mut gap = requests.to_vec();
    gap[0].auxiliary_outputs.motion_vectors = false;
    let _gap = draw(renderer, context, &gap, "e68-life-one-view-gap");
    let resumed = draw(renderer, context, requests, "e68-life-one-view-resume");
    for metadata in &resumed.metadata {
        for y in metadata.rect.y..metadata.rect.y + metadata.rect.height {
            for x in metadata.rect.x..metadata.rect.x + metadata.rect.width {
                let index = (y * EXTENT[0] + x) as usize;
                if resumed.id(index) != 0 {
                    assert_eq!(
                        resumed.motion(index),
                        [
                            0.0,
                            0.0,
                            f64::from(u8::from(metadata.view_id != requests[0].id)),
                            1.0
                        ]
                    );
                }
            }
        }
    }
    let mut gap = requests.to_vec();
    for request in &mut gap {
        request.auxiliary_outputs.motion_vectors = false;
    }
    let _gap = draw(renderer, context, &gap, "e68-life-motion-gap");
    assert_eq!(renderer.scene.temporal_submitted_sequence(), None);
    let resumed = draw(renderer, context, requests, "e68-life-gap-resume");
    oracle::validity(&resumed, false);
    let steady = draw(renderer, context, requests, "e68-life-gap-steady");
    oracle::displacement(&steady, requests, [0.0; 2]);
    for request in requests.iter_mut() {
        request.view_camera.as_mut().unwrap().cut_revision += 1;
    }
    let cut = draw(renderer, context, requests, "e68-life-camera-cut");
    oracle::validity(&cut, false);
    let steady = draw(renderer, context, requests, "e68-life-cut-steady");
    oracle::displacement(&steady, requests, [0.0; 2]);
}
