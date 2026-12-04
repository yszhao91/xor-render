//! 真配置选择生产帧图；默认深度路线和休眠目录不创建四PSO或额外资源。
use super::*;
use crate::canvas_wgpu::scene::light_clusters::ClusterPlan;
use crate::production::ProductionRendererConfig;

pub(super) fn explicit_only(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = fixture::data(payload, 1024, false);
    let mut requests = fixture::requests(&scene);
    requests[0].auxiliary_outputs = Default::default();
    let make = |config| {
        let mut renderer =
            WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
        renderer
    };
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_light_depth: true,
        shadow_quality: ShadowQuality::Disabled,
        gpu_environment_ibl: false,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(!config.gpu_local_light_directory);
    let mut original = make(config);
    let reference = capture::encode(&mut original, context, &requests)
        .submit(context, "e76-directory-default-off-original-depth");
    baseline(&original, context, true);
    let mut enabled = make(ProductionRendererConfig {
        gpu_local_light_directory: true,
        ..config
    });
    let actual = capture::encode(&mut enabled, context, &requests)
        .submit(context, "e76-directory-explicit-on");
    assert_eq!(actual, reference);
    inspection::graph(&enabled, true);
    assert!(enabled.scene.local_lighting.directory_program.is_some());
    assert_eq!(enabled.diagnostics().scene_programs.prepared_pipelines, 4);
    assert_eq!(enabled.diagnostics().local_lighting.directory_views, 1);
    assert_eq!(
        enabled.diagnostics().local_lighting.tracked_budget_bytes,
        config.local_lighting_budget_bytes
    );

    // depth关闭时保留作者true，但实际仍为原XY路线，不偷偷开启Z/目录。
    let mut xy = make(ProductionRendererConfig {
        gpu_local_light_depth: false,
        ..config
    });
    let xy_image =
        capture::encode(&mut xy, context, &requests).submit(context, "e76-directory-xy-reference");
    let mut dormant = make(ProductionRendererConfig {
        gpu_local_light_depth: false,
        gpu_local_light_directory: true,
        ..config
    });
    let dormant_image = capture::encode(&mut dormant, context, &requests)
        .submit(context, "e76-directory-dormant-without-depth");
    assert_eq!(dormant_image, xy_image);
    assert_eq!(dormant_image, reference);
    assert!(dormant.scene.config.gpu_local_light_directory);
    baseline(&xy, context, false);
    baseline(&dormant, context, false);
}

fn baseline(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, depth: bool) {
    inspection::graph(renderer, false);
    assert!(renderer.scene.local_lighting.directory_program.is_none());
    assert_eq!(renderer.diagnostics().scene_programs.prepared_pipelines, 0);
    let view = &renderer.scene.local_lighting.views[0];
    assert!(view.directory.is_none() && view.plan.directory.is_none());
    let expected =
        ClusterPlan::new_depth(&context.device().limits(), 64, 64, 1024, u64::MAX, depth).unwrap();
    // 独立原bitmap公式；实际Buffer、诊断和同版Graph范围三者必须一致。
    let mask_bytes = (4 + if depth { 32 } else { 0 }) * 32 * 4;
    assert_eq!(expected.mask_bytes, mask_bytes);
    assert_eq!(view.mask.size(), mask_bytes);
    let stats = renderer.diagnostics().local_lighting;
    assert_eq!(stats.depth_clustering, depth);
    assert_eq!(stats.compute_dispatches, 1);
    assert_eq!(stats.directory_views, 0);
    assert_eq!(stats.directory_scratch_bytes, 0);
    assert_eq!(stats.directory_uniform_bytes, 0);
    assert_eq!(stats.tile_mask_capacity_bytes, mask_bytes);
    assert_eq!(stats.tracked_budget_bytes, 64 * 1024 * 1024);
    let graph = renderer.scene.graph.local_light_directory_layout();
    assert_eq!(graph.views().len(), 1);
    assert!(graph.views()[0].directory.is_none());
    assert_eq!(graph.views()[0].mask.capacity_bytes, mask_bytes);
    assert_eq!(graph.views()[0].params.capacity_bytes, 160);
    let tiles = renderer
        .diagnostics()
        .cpu_pass_timings
        .iter()
        .find(|p| p.pass == ProductionPass::LocalLightTiles)
        .unwrap();
    assert_eq!(tiles.work.compute_dispatches, 1);
    assert_eq!(tiles.work.pipeline_bind_calls, 1);
    assert_eq!(tiles.work.resource_bind_calls, 1);
}
