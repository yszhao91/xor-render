//! 严格比真实private inputs与已提交GPU原件；编码A不等于previous A。
use super::*;

pub(super) fn submitted_and_cancelled(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    observed: &mut Vec<owners::Inputs>,
) -> capture::Capture {
    let first = capture::draw(renderer, context, requests, observed, "e69-history-first");
    first.valid(false);
    first.current_only();
    let steady = capture::draw(renderer, context, requests, observed, "e69-history-steady");
    steady.valid(true);
    steady.previous_is(&first);
    assert!(
        steady.reactive.iter().any(|value| *value > 0),
        "实际Blend覆盖不能全零"
    );
    assert!(steady.reactive.contains(&0), "真实无覆盖区域必须存在");
    let taa = renderer
        .diagnostics()
        .cpu_pass_timings
        .iter()
        .find(|pass| pass.pass == ProductionPass::TemporalAa)
        .unwrap();
    assert_eq!(taa.work.draw_calls, 2, "真实两view TAA而非CPU名义历史");
    assert_eq!(renderer.diagnostics().work.texture_copy_commands, 3);
    assert_eq!(
        renderer.diagnostics().work.texture_copy_bytes,
        u64::from(EXTENT[0]) * u64::from(EXTENT[1]) * 9
    );
    fixture::translate(renderer, [0.125, 0.0, 0.0]);
    let a = capture::encode(renderer, context, requests).unwrap();
    observed.push(a.inputs.clone());
    fixture::translate(renderer, [0.125, 0.0, 0.0]);
    let b = capture::encode(renderer, context, requests).unwrap();
    observed.push(b.inputs.clone());
    owners::different(&a.inputs, &b.inputs);
    let before = renderer.scene.temporal_submitted_sequence();
    assert_eq!(
        before,
        Some(steady.motion.submission),
        "两个新encode不得发布历史"
    );
    let a = capture::submit(a, context, "e69-history-late-a");
    a.valid(true);
    a.previous_is(&steady);
    assert_ne!(
        a.reactive, steady.reactive,
        "实际移动Blend覆盖必须改变，排除全零或恒定mask假通过"
    );
    assert_ne!(
        a.resolved, steady.resolved,
        "A/S图像必须实际不同，排除恒定色false positive"
    );
    let b = capture::submit(b, context, "e69-history-late-b");
    b.valid(true);
    b.previous_is(&a);
    assert_eq!(
        renderer.scene.temporal_submitted_sequence(),
        Some(b.motion.submission)
    );
    // 在B已编码后才取消A，避免新recovery提前invalid掩盖latest-submitted合同。
    fixture::translate(renderer, [0.125, 0.0, 0.0]);
    let cancelled = capture::encode(renderer, context, requests).unwrap();
    observed.push(cancelled.inputs.clone());
    fixture::translate(renderer, [0.125, 0.0, 0.0]);
    let survivor = capture::encode(renderer, context, requests).unwrap();
    observed.push(survivor.inputs.clone());
    owners::different(&cancelled.inputs, &survivor.inputs);
    drop(cancelled);
    assert_eq!(
        renderer.scene.temporal_submitted_sequence(),
        Some(b.motion.submission)
    );
    let survivor = capture::submit(survivor, context, "e69-history-cancel-a-keep-b");
    survivor.valid(true);
    survivor.previous_is(&b);
    assert_ne!(
        survivor.reactive, b.reactive,
        "取消A后幸存B的新覆盖必须与真正previous S不同"
    );
    assert_eq!(
        renderer.scene.temporal_submitted_sequence(),
        Some(survivor.motion.submission)
    );
    survivor
}

pub(super) fn reorder_and_recovery(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    observed: &mut Vec<owners::Inputs>,
) {
    let mut reordered = requests.to_vec();
    reordered.reverse();
    let frame = capture::draw(
        renderer,
        context,
        &reordered,
        observed,
        "e69-history-logical-reorder",
    );
    frame.valid(true);
    assert_eq!(frame.flags(0)[1], 1);
    assert_eq!(frame.flags(1)[1], 0);
    let original = capture::draw(
        renderer,
        context,
        requests,
        observed,
        "e69-history-original-order",
    );
    original.valid(true);
    assert_eq!(original.flags(0)[1], 1);
    assert_eq!(original.flags(1)[1], 0);
    assert_eq!(requests.len(), 2, "同合同固定两logical view");
    for (slot, request) in requests.iter().enumerate() {
        let rect = request.rect.clipped(EXTENT[0], EXTENT[1]).unwrap();
        assert_eq!(
            &original.uniforms[slot * 16 + 8..slot * 16 + 12],
            &[
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32
            ]
            .map(f32::to_bits)
        );
    }
    let cancelled = capture::encode(renderer, context, requests).unwrap();
    observed.push(cancelled.inputs.clone());
    let sequence = renderer.scene.temporal_submitted_sequence();
    drop(cancelled);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), sequence);
    let recovered = capture::draw(
        renderer,
        context,
        requests,
        observed,
        "e69-history-recovery-first",
    );
    recovered.valid(false);
    recovered.current_only();
    let stable = capture::draw(
        renderer,
        context,
        requests,
        observed,
        "e69-history-recovery-steady",
    );
    stable.valid(true);
    stable.previous_is(&recovered);
}
