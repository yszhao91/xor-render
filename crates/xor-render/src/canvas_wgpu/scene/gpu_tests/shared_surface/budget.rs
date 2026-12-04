//! 真实辅助输出在PSO与目标额度不足时不发布旧帧之外的任何GPU状态。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "真实GPU：辅助PSO准确额度拒绝/准入、目标原额度拒绝与按需mask转换"]
fn shared_surface_budget_refusal_and_demand_transitions_preserve_old_frame() {
    let context = fixture::context(false);
    let mut renderer = fixture::renderer(&context, SceneMsaaMode::Disabled, 0);
    let none = fixture::requests(CanvasAuxiliaryOutputs::NONE);
    let (baseline, _, _) = submit(
        encode(&mut renderer, &context, EXTENT, &none).unwrap(),
        &context,
        "e65-budget-baseline",
    );
    drop(renderer.upload_pool.begin(context.device()).unwrap());
    let limit = renderer.scene.target_budget.used_bytes();
    let hdr = renderer.scene.targets.as_ref().unwrap().hdr.clone();
    let graph = renderer.scene.graph.clone();
    let before = renderer.diagnostics().scene_programs.prepared_pipelines;
    renderer.scene.config.scene_optional_pipeline_limit = before + 4;
    renderer.scene.test_fail_program_preparation = true;
    let error = encode(&mut renderer, &context, EXTENT, &fixture::requests(ALL))
        .err()
        .unwrap();
    assert!(
        matches!(error, CanvasRenderError::SceneProgramBudgetExceeded {
        prepared_pipelines, requested_pipelines: 5, max_pipelines
    } if prepared_pipelines == before && max_pipelines == before + 4)
    );
    assert!(
        renderer.scene.test_fail_program_preparation,
        "预算拒绝必须先于真实编译Scope"
    );
    assert_eq!(renderer.scene.target_budget.used_bytes(), limit);
    assert_eq!(renderer.scene.targets.as_ref().unwrap().hdr, hdr);
    assert_eq!(renderer.scene.graph, graph);
    assert!(renderer.scene.surface_identity.is_none());
    renderer.scene.test_fail_program_preparation = false;
    renderer.scene.config.scene_optional_pipeline_limit = before + 5;
    let (actual, _, _) = submit(
        encode(&mut renderer, &context, EXTENT, &fixture::requests(ALL)).unwrap(),
        &context,
        "e65-budget-exact",
    );
    assert_eq!(actual, baseline);
    assert_eq!(
        renderer
            .diagnostics()
            .scene_programs
            .frame_created_pipelines,
        5
    );
    renderer.scene.config.scene_optional_pipeline_limit = 128;
    for mask in [
        CanvasAuxiliaryOutputs {
            depth: true,
            ..Default::default()
        },
        CanvasAuxiliaryOutputs {
            normal_roughness: true,
            ..Default::default()
        },
        CanvasAuxiliaryOutputs {
            object_id: true,
            ..Default::default()
        },
        CanvasAuxiliaryOutputs::NONE,
    ] {
        let (actual, outputs, _) = submit(
            encode(&mut renderer, &context, EXTENT, &fixture::requests(mask)).unwrap(),
            &context,
            &format!("e65-demand-mask-{}", mask.bits()),
        );
        assert_eq!(actual, baseline);
        assert_eq!(outputs.len(), if mask.is_empty() { 0 } else { 2 });
        for (_, depth, normal, id) in outputs {
            assert_eq!(!depth.is_empty(), mask.depth);
            assert_eq!(!normal.is_empty(), mask.normal_roughness);
            assert_eq!(!id.is_empty(), mask.object_id);
        }
        assert_eq!(renderer.scene.surface_identity.is_some(), mask.object_id);
        assert_eq!(
            renderer.scene.graph.auxiliary_outputs_layout().enabled(),
            !mask.is_empty()
        );
    }
    // 将独立renderer额度固定为已测的无辅助实际容量，不能为拒绝测试抬额度。
    let mut config = renderer.scene.config;
    config.target_budget_bytes = limit;
    let mut constrained =
        WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    let (scene, assets) = fixture::scene_assets();
    constrained.set_display_style(CanvasDisplayStyle::Shaded);
    constrained.set_gizmo_mode(CanvasGizmoMode::Hidden);
    constrained.set_assets(&assets);
    constrained.set_scene(&scene);
    let (old, _, _) = submit(
        encode(&mut constrained, &context, EXTENT, &none).unwrap(),
        &context,
        "e65-target-budget-old",
    );
    drop(constrained.upload_pool.begin(context.device()).unwrap());
    let frame_index = constrained.diagnostics().frame_index;
    let graph = constrained.scene.graph.clone();
    let hdr = constrained.scene.targets.as_ref().unwrap().hdr.clone();
    assert!(matches!(
        encode(&mut constrained, &context, EXTENT, &fixture::requests(ALL)),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产帧附件",
            ..
        })
    ));
    assert_eq!(constrained.diagnostics().frame_index, frame_index);
    assert_eq!(constrained.scene.target_budget.used_bytes(), limit);
    assert_eq!(constrained.scene.graph, graph);
    assert_eq!(constrained.scene.targets.as_ref().unwrap().hdr, hdr);
    assert!(constrained.scene.surface_identity.is_none());
    let (retried, _, _) = submit(
        encode(&mut constrained, &context, EXTENT, &none).unwrap(),
        &context,
        "e65-target-budget-retry",
    );
    assert_eq!(old, retried);
}
