//! 同封套第二prepare故障和真实弱Device/目标费用门；失败不发布submitted权威。
use super::*;
use xor_gpu::{GpuContext, GpuFrameEncoder, GpuFrameSubmitError};

fn encode_into(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    frame: &mut GpuFrameEncoder,
    requests: &[RenderCanvasRequest],
) {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    renderer
        .render_frame(
            frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: EXTENT[0],
                height: EXTENT[1],
                sample_count: 1,
            },
            requests,
        )
        .unwrap();
}
pub(super) fn atomic_failure(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut second = fixture::renderer(
        context,
        scene,
        assets,
        fixture::config(SceneMsaaMode::Disabled, 0),
    );
    let baseline = capture::submit(
        capture::encode(&mut second, context, requests).unwrap(),
        context,
        "e68-protocol-second-baseline",
    );
    oracle::validity(&baseline, false);
    let before = [
        renderer.scene.temporal_submitted_sequence(),
        second.scene.temporal_submitted_sequence(),
    ];
    let mut frame = context.create_frame_encoder(Some("E68 all participants prepare failure"));
    encode_into(renderer, context, &mut frame, requests);
    encode_into(&mut second, context, &mut frame, requests);
    second.scene.fail_next_temporal_prepare();
    let error = match context.submit_frame(frame.finish()) {
        Err(error) => error,
        Ok(_) => panic!("第二prepare真实拒绝前不得Queue.submit"),
    };
    let after = [
        renderer.scene.temporal_submitted_sequence(),
        second.scene.temporal_submitted_sequence(),
    ];
    json(
        "e68-protocol-atomic-rejection",
        serde_json::json!({"before":before,"after":after,"error":error.to_string()}),
    );
    assert!(matches!(error, GpuFrameSubmitError::Preparation(_)));
    assert_eq!(before, after);
    // 不同实际Context不能提交本封套；不依赖裸Device Eq或伪bool来源证明。
    let other = super::super::shared_surface::fixture::context(false);
    let pending = capture::encode(&mut second, context, requests).unwrap();
    assert!(matches!(
        other.submit_frame(pending.frame.finish()),
        Err(GpuFrameSubmitError::ContextMismatch)
    ));
    assert_eq!(second.scene.temporal_submitted_sequence(), before[1]);
}
pub(super) fn gates(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    requests: &[RenderCanvasRequest],
) {
    let weak = super::super::shared_surface::fixture::context(true);
    let mut attributes = fixture::renderer(
        &weak,
        scene,
        assets,
        fixture::config(SceneMsaaMode::Disabled, 0),
    );
    let before = owners::Ledgers::new(&attributes).used();
    let error = match capture::encode(&mut attributes, &weak, requests) {
        Err(error) => error,
        Ok(_) => panic!("无vertex Storage不得伪造motion零输出"),
    };
    json(
        "e68-protocol-weak-device",
        serde_json::json!({"error":error.to_string(),"limits":format!("{:?}",weak.device().limits())}),
    );
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::UnsupportedMotionVectors { .. }
    ));
    assert_eq!(
        attributes.scene.surface_outputs.prepared_pipeline_count(),
        0
    );
    assert!(attributes.scene.temporal_submitted_sequence().is_none());
    assert_eq!(before, owners::Ledgers::new(&attributes).used());
    // 由真实无motion生产帧测量原target容量作为有限额度，不盲加quota。
    let mut no_motion = requests.to_vec();
    for request in &mut no_motion {
        request.auxiliary_outputs.motion_vectors = false;
    }
    let mut baseline = fixture::renderer(
        context,
        scene,
        assets,
        fixture::config(SceneMsaaMode::Disabled, 0),
    );
    let _capture = capture::submit(
        capture::encode(&mut baseline, context, &no_motion).unwrap(),
        context,
        "e68-protocol-budget-baseline",
    );
    let limit = baseline.scene.target_budget.used_bytes();
    let mut config = fixture::config(SceneMsaaMode::Disabled, 0);
    config.target_budget_bytes = limit;
    let mut tight = fixture::renderer(context, scene, assets, config);
    let _capture = capture::submit(
        capture::encode(&mut tight, context, &no_motion).unwrap(),
        context,
        "e68-protocol-budget-exact-base",
    );
    let ledgers = owners::Ledgers::new(&tight);
    let before = ledgers.used();
    let frame = tight.diagnostics().frame_index;
    let sequence = tight.scene.temporal_submitted_sequence();
    let error = match capture::encode(&mut tight, context, requests) {
        Err(error) => error,
        Ok(_) => panic!("原目标费已满时必须联合拒绝motion新增附件/Uniform"),
    };
    json(
        "e68-protocol-budget-rejection",
        serde_json::json!({"limit":limit,"before":before,"after":ledgers.used(),"error":error.to_string()}),
    );
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded { .. }
    ));
    assert_eq!(frame, tight.diagnostics().frame_index);
    assert_eq!(sequence, tight.scene.temporal_submitted_sequence());
    assert_eq!(before, ledgers.used(), "纯计划失败必须退还联合预留");
    assert!(tight.scene.surface_outputs.test_motion_inputs().is_none());
}
