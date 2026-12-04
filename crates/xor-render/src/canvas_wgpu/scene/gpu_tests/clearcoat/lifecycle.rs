//! 空视口、管线早拒绝、取消恢复与实际旧BG/128B票据的最后owner合同。
use super::*;
fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<xor_gpu::GpuFrameCommands, CanvasRenderError> {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E75 coat lifecycle"));
    renderer.render_frame(
        &mut frame,
        WgpuCanvasAttachments {
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: EXTENT[0],
            height: EXTENT[1],
            sample_count: 1,
        },
        requests,
    )?;
    Ok(frame.finish())
}
pub(super) fn check(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = data::data(payload);
    let request = data::request();
    let mut renderer = data::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Geometric,
        false,
        SceneMsaaMode::Disabled,
    );
    let empty = encode(&mut renderer, context, &[]).unwrap();
    context.submit_frame(empty).unwrap();
    super::super::target_budget::support::wait(context.device());
    assert_eq!(renderer.scene.pipelines.coating_pipeline_count(), 0);
    let cache = renderer.scene.materials.as_ref().unwrap();
    let cold = cache.test_coating_owners();
    assert_eq!(cold.len(), 1);
    assert!(cache.test_coated_bindings_with_resources().is_empty());
    let ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let texture_ledger = renderer.scene.resident_texture_budget.clone();
    let target_ledger = renderer.scene.target_budget.clone();
    let before = ledger.used_bytes();
    let cold_identity = cold[0].1.allocation_identity();
    let render = encode(&mut renderer, context, std::slice::from_ref(&request)).unwrap();
    context.submit_frame(render).unwrap();
    super::super::target_budget::support::wait(context.device());
    let cache = renderer.scene.materials.as_ref().unwrap();
    assert!(!cache.test_coated_bindings_with_resources().is_empty());
    assert_eq!(
        cache.test_coating_owners()[0].1.allocation_identity(),
        cold_identity
    );
    assert_eq!(
        ledger.used_bytes(),
        before,
        "NoRender到Render复用既有80/208/128 owner"
    );
    drop(cold);
    let held = cache.test_coated_bindings_with_resources();
    let mut changed = scene.clone();
    changed.objects[0]
        .material
        .inline_textures
        .clearcoat
        .as_mut()
        .unwrap()
        .coordinates
        .normal
        .as_mut()
        .unwrap()
        .offset[0] += 0.125;
    renderer.set_scene(&changed);
    let cancelled = encode(&mut renderer, context, std::slice::from_ref(&request)).unwrap();
    drop(cancelled);
    let retry = encode(&mut renderer, context, std::slice::from_ref(&request)).unwrap();
    context.submit_frame(retry).unwrap();
    super::super::target_budget::support::wait(context.device());
    let changed_owners = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_coating_owners();
    assert_ne!(changed_owners[0].1.allocation_identity(), cold_identity);
    drop(changed_owners);
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert!(
        ledger.used_bytes() >= 128 && texture_ledger.used_bytes() > 0,
        "旧实际BG持同版参数/贴图票据"
    );
    drop(held);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(ledger.used_bytes(), 0);
    assert_eq!(texture_ledger.used_bytes(), 0);
    assert_eq!(target_ledger.used_bytes(), 0);
    early_budget(context, &scene, &assets);
    no_render_cancel(context, &scene, &assets);
}
fn early_budget(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut config = super::super::normal_moments::fixture::renderer(
        context,
        scene,
        assets,
        SpecularAaMode::Geometric,
        SceneMsaaMode::Disabled,
        false,
    )
    .scene
    .config;
    config.scene_optional_pipeline_limit = 0;
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(crate::canvas_scene::CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    let empty = encode(&mut renderer, context, &[]).unwrap();
    context.submit_frame(empty).unwrap();
    super::super::target_budget::support::wait(context.device());
    let cache = renderer.scene.materials.as_ref().unwrap();
    let old = cache.test_coating_owners();
    let ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let target = renderer.scene.target_budget.clone();
    let fees = (ledger.used_bytes(), target.used_bytes());
    let mut request = data::request();
    request.auxiliary_outputs = CanvasAuxiliaryOutputs::NONE;
    assert!(matches!(
        encode(&mut renderer, context, &[request]),
        Err(CanvasRenderError::SceneProgramBudgetExceeded { .. })
    ));
    assert_eq!((ledger.used_bytes(), target.used_bytes()), fees);
    assert_eq!(renderer.scene.pipelines.coating_pipeline_count(), 0);
    assert_eq!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_coating_owners()[0]
            .0,
        old[0].0
    );
    drop(old);
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(ledger.used_bytes(), 0);
    assert_eq!(target.used_bytes(), 0);
}

// 空视口也可能提交普通资源上传；取消后新代恢复不能把旧128B提前退款。
fn no_render_cancel(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut renderer = data::renderer(
        context,
        scene,
        assets,
        SpecularAaMode::Geometric,
        false,
        SceneMsaaMode::Disabled,
    );
    let pending = encode(&mut renderer, context, &[]).unwrap();
    let cache = renderer.scene.materials.as_ref().unwrap();
    let held = cache.test_coating_owners();
    assert_eq!(held.len(), 1);
    let old_identity = held[0].1.allocation_identity();
    let old_bytes = held[0].0.size();
    assert_eq!(old_bytes, held[0].1.bytes());
    assert_eq!(renderer.scene.pipelines.coating_pipeline_count(), 0);
    let scene_ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let texture_ledger = renderer.scene.resident_texture_budget.clone();
    let target_ledger = renderer.scene.target_budget.clone();
    drop(pending);
    // 128B已mapped初始化且不可变，取消未改变key时复用合法；真正UV变化才应产生新代。
    let mut changed = scene.clone();
    changed.objects[0]
        .material
        .inline_textures
        .clearcoat
        .as_mut()
        .unwrap()
        .coordinates
        .normal
        .as_mut()
        .unwrap()
        .offset[0] += 0.0625;
    renderer.set_scene(&changed);
    let request = data::request();
    let actual = super::super::normal_moments::capture::draw(
        &mut renderer,
        context,
        &request,
        "e75-cancel-norender-replaced",
    );
    // 同新作者快照经原完整入口独立fresh，严格证明取消后的参数/纹理上传实际恢复。
    let mut fresh = data::renderer(
        context,
        &changed,
        assets,
        SpecularAaMode::Geometric,
        false,
        SceneMsaaMode::Disabled,
    );
    let expected = super::super::normal_moments::capture::draw(
        &mut fresh,
        context,
        &request,
        "e75-cancel-norender-fresh",
    );
    super::super::normal_moments::capture::equal(&actual, &expected);
    drop(fresh);
    super::super::target_budget::support::wait(context.device());
    let current = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_coating_owners();
    assert_eq!(current.len(), 1);
    assert_ne!(
        current[0].1.allocation_identity(),
        old_identity,
        "取消后真实UV改变必须新建不可变128B代，旧观察者保原代"
    );
    drop(current);
    let before = scene_ledger.used_bytes();
    drop(held);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(
        before - scene_ledger.used_bytes(),
        old_bytes,
        "最后旧观察者只退真实128B，不把新代owner归还"
    );
    assert!(!renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_coated_bindings_with_resources()
        .is_empty());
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
}
