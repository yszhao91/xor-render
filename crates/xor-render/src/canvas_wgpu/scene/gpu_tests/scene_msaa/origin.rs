//! 实际Context身份通过Arc边界验证；不使用可能跨Instance同值的Device Eq。
use super::super::target_budget::support::uniform_bytes;
use super::{fixture::*, *};

#[test]
#[ignore = "真实GPU：两次闭合Instance/Adapter/Device工厂，错误Context在场景/附件变更前拒绝"]
fn msaa4x_foreign_context_is_rejected_before_mutation_and_same_arc_clone_renders() {
    let own = context();
    for mode in [
        SceneMsaaMode::Msaa4x,
        SceneMsaaMode::Msaa4xSampledPbr,
        SceneMsaaMode::Msaa4xSampleShading,
    ] {
        let result =
            WgpuCanvasRenderer::try_with_config(own.device(), FORMAT, 1, config(mode, u64::MAX));
        assert!(matches!(
            result,
            Err(crate::canvas_wgpu::CanvasRenderError::UnsupportedSceneMsaa { .. })
        ));
    }
    let foreign = context();
    assert!(!Arc::ptr_eq(&own, &foreign));
    let mut renderer = renderer(&own, config(SceneMsaaMode::Msaa4x, u64::MAX), 1);
    let request = request(
        "MSAA来源",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Scene3D,
    );
    let revision = renderer.scene_revision();
    let raw_error = encode(
        &mut renderer,
        &own,
        [64, 64],
        std::slice::from_ref(&request),
        1,
        false,
        false,
    )
    .err()
    .expect("scoped渲染器不得绕过公开Context入口");
    assert_eq!(
        raw_error,
        crate::canvas_wgpu::CanvasRenderError::GpuContextRequired
    );
    let error = encode(
        &mut renderer,
        &foreign,
        [64, 64],
        std::slice::from_ref(&request),
        1,
        true,
        false,
    )
    .err()
    .expect("错误Context必须在任何主图或资源提交前结构化拒绝");
    assert_eq!(
        error,
        crate::canvas_wgpu::CanvasRenderError::GpuContextMismatch
    );
    assert!(renderer.scene.targets.is_none());
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        uniform_bytes(&renderer)
    );
    assert_eq!(renderer.scene_revision(), revision);
    assert!(renderer.scene_dirty && renderer.assets_dirty);
    let actual = capture(
        &mut renderer,
        &Arc::clone(&own),
        std::slice::from_ref(&request),
    );
    let report = serde_json::json!({ "schema":"XOR_SCENE_MSAA_CONTEXT_REJECTION_V1", "rejection":error.to_string(), "raw_entry_rejection":raw_error.to_string(), "pointer_identity":"distinct factory contexts rejected; Arc clone accepted", "raw_encoder_view_origin":"trusted host contract; arbitrary public target provenance not inferred", "diagnostics":renderer.diagnostics() });
    super::super::image::save(
        "msaa4x-context-rejection",
        "json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    save("msaa4x-context-retry", &renderer, &own, &actual);
}
