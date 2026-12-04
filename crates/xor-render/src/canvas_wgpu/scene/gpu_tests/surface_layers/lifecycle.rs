//! 同原全live账本的128B冷owner、取消恢复、旧BG与PSO早拒绝。
use super::*;
use crate::canvas_wgpu::{CanvasRenderError, WgpuCanvasAttachments};
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<xor_gpu::GpuFrameCommands, CanvasRenderError> {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E80 layer owners"));
    renderer.render_frame(
        &mut frame,
        WgpuCanvasAttachments {
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: 48,
            height: 48,
            sample_count: 1,
        },
        requests,
    )?;
    Ok(frame.finish())
}
pub(super) fn check(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = fixture::data(payload);
    let mut renderer = fixture::renderer(context, &scene, &assets, false, SceneMsaaMode::Disabled);
    let empty = encode(&mut renderer, context, &[]).unwrap();
    context.submit_frame(empty).unwrap();
    super::super::target_budget::support::wait(context.device());
    assert_eq!(renderer.scene.pipelines.main_layer_pipeline_count(), 0);
    let cache = renderer.scene.materials.as_ref().unwrap();
    let cold = cache.test_surface_layer_owners();
    assert_eq!(cold.len(), 1);
    assert_eq!(cold[0].0.size(), 128);
    assert_eq!(cold[0].1.bytes(), 128);
    assert!(cache.test_surface_layer_bindings().is_empty());
    let identity = cold[0].1.allocation_identity();
    fixture::ready(&mut renderer, context, "e80-owner-ready", false);
    let cache = renderer.scene.materials.as_ref().unwrap();
    assert_eq!(
        cache.test_surface_layer_owners()[0].1.allocation_identity(),
        identity
    );
    drop(cold);
    let held = cache.test_surface_layer_bindings();
    assert!(!held.is_empty());
    let old = cache.test_surface_layer_owners();
    let scene_ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let texture_ledger = renderer.scene.resident_texture_budget.clone();
    let target_ledger = renderer.scene.target_budget.clone();
    let mut changed = scene.clone();
    changed.objects[0]
        .material
        .inline_textures
        .anisotropy
        .as_mut()
        .unwrap()
        .coordinates
        .texture
        .as_mut()
        .unwrap()
        .offset[0] += 0.125;
    renderer.set_scene(&changed);
    let cancelled = encode(&mut renderer, context, &[fixture::request()]).unwrap();
    drop(cancelled);
    let actual = fixture::ready(&mut renderer, context, "e80-owner-cancel-retry", false);
    let next = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_surface_layer_owners();
    assert_ne!(
        next[0].1.allocation_identity(),
        identity,
        "真实UV内容变化必须新128B代"
    );
    drop(next);
    let mut fresh = fixture::renderer(context, &changed, &assets, false, SceneMsaaMode::Disabled);
    let expected = fixture::ready(&mut fresh, context, "e80-owner-fresh", false);
    capture::equal(&actual, &expected);
    drop(fresh);
    super::super::target_budget::support::wait(context.device());
    drop(held);
    let before = scene_ledger.used_bytes();
    drop(old);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(
        before - scene_ledger.used_bytes(),
        128,
        "最后观察者精确退旧128B，其他同源owner仍由新代持有"
    );
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(
        (
            scene_ledger.used_bytes(),
            texture_ledger.used_bytes(),
            target_ledger.used_bytes()
        ),
        (0, 0, 0)
    );
    early(context, &scene, &assets);
}
fn early(context: &Arc<GpuContext>, scene: &CanvasSceneSnapshot, assets: &RenderAssetSnapshot) {
    let mut config = fixture::renderer(context, scene, assets, false, SceneMsaaMode::Disabled)
        .scene
        .config;
    config.scene_optional_pipeline_limit = 0;
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    context
        .submit_frame(encode(&mut renderer, context, &[]).unwrap())
        .unwrap();
    super::super::target_budget::support::wait(context.device());
    let budget = renderer.scene.instance_buffers.resource_budget().clone();
    let old = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_surface_layer_owners();
    let fees = budget.used_bytes();
    let mut request = fixture::request();
    request.auxiliary_outputs = crate::canvas::CanvasAuxiliaryOutputs::NONE;
    assert!(matches!(
        encode(&mut renderer, context, &[request]),
        Err(CanvasRenderError::SceneProgramBudgetExceeded { .. })
    ));
    assert_eq!(budget.used_bytes(), fees);
    assert_eq!(renderer.scene.pipelines.main_layer_pipeline_count(), 0);
    assert_eq!(
        old[0].1.allocation_identity(),
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_surface_layer_owners()[0]
            .1
            .allocation_identity()
    );
    drop(old);
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(budget.used_bytes(), 0);
}
