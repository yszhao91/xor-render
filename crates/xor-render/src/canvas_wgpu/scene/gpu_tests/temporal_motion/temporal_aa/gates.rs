//! 由真实TAA生产帧持有费用建立早拒绝门；不提高原额度或猜驱动显存。
use super::*;

pub(super) fn budget_rejection(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    requests: &[RenderCanvasRequest],
) {
    let mut measured = fixture::renderer(context, scene, assets, config());
    let _baseline = capture::submit(
        capture::encode(&mut measured, context, requests).unwrap(),
        context,
        "e69-history-budget-baseline",
    );
    // 大多数资源由当前BG/immutable baseline保持；另16B capture参数只活至GPU完成。
    let alive = measured.scene.target_budget.used_bytes();
    let mut config = config();
    config.target_budget_bytes = alive;
    let mut tight = fixture::renderer(context, scene, assets, config);
    let ledgers = super::super::owners::Ledgers::new(&tight);
    let before = ledgers.used();
    let diagnostics = tight.diagnostics().clone();
    let error = match capture::encode(&mut tight, context, requests) {
        Err(error) => error,
        Ok(_) => panic!("原all-alive限额还不足瞬时capture16时必须联合拒绝"),
    };
    json(
        "e69-history-budget-rejection",
        serde_json::json!({"measured_alive":alive,"limit":config.target_budget_bytes,
        "before":before,"after":ledgers.used(),"error":error.to_string()}),
    );
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded { .. }
    ));
    assert_eq!(before, ledgers.used());
    assert_eq!(diagnostics.frame_index, tight.diagnostics().frame_index);
    assert_eq!(diagnostics.work, tight.diagnostics().work);
    assert!(tight.scene.temporal_submitted_sequence().is_none());
    assert!(tight.scene.temporal_aa.test_color_inputs().is_none());
    assert_eq!(tight.scene.temporal_aa.prepared_pipeline_count(), 0);
    drop((measured, tight));
    super::super::super::target_budget::support::wait(context.device());
    ledgers.zero();
}
