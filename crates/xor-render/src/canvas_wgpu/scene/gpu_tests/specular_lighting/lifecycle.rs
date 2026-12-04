//! NoRender/PSO早拒绝/实际UV新代/旧BG及128B最后owner退款，全部沿同原账本。
use super::*;
mod weak;
pub(super) use weak::check as weak;
fn wait(context: &Arc<GpuContext>) {
    super::super::target_budget::support::wait(context.device());
}
pub(super) fn check(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = data::data(payload);
    let config = data::config(
        SpecularAaMode::GeometricAndTexture,
        false,
        SceneMsaaMode::Disabled,
    );
    let mut renderer = data::renderer(context, &scene, &assets, config);
    context
        .submit_frame(capture::commands(&mut renderer, context, &[]).unwrap())
        .unwrap();
    wait(context);
    assert_eq!(renderer.scene.pipelines.specular_pipeline_count(), 0);
    let cache = renderer.scene.materials.as_ref().unwrap();
    let cold = cache.test_specular_owners();
    assert_eq!(cold.len(), 1);
    assert!(cache.test_specular_bindings_with_resources().is_empty());
    let scene_ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let textures = renderer.scene.resident_texture_budget.clone();
    let target = renderer.scene.target_budget.clone();
    let before = scene_ledger.used_bytes();
    let old_identity = cold[0].1.allocation_identity();
    let old_bytes = cold[0].0.size();
    assert_eq!(old_bytes, 128);
    assert_eq!(old_bytes, cold[0].1.bytes());
    let request = data::request();
    let original = capture::draw(
        &mut renderer,
        context,
        std::slice::from_ref(&request),
        "e77-norender-to-render",
    );
    wait(context);
    assert_eq!(scene_ledger.used_bytes(), before);
    assert_eq!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_specular_owners()[0]
            .1
            .allocation_identity(),
        old_identity
    );
    let held = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_specular_bindings_with_resources();
    assert!(!held.is_empty());
    let mut changed = scene.clone();
    changed.objects[0]
        .material
        .inline_textures
        .specular
        .as_mut()
        .unwrap()
        .coordinates
        .factor
        .as_mut()
        .unwrap()
        .offset[0] += 0.0625;
    renderer.set_scene(&changed);
    let cancelled =
        capture::commands(&mut renderer, context, std::slice::from_ref(&request)).unwrap();
    drop(cancelled);
    let actual = capture::draw(
        &mut renderer,
        context,
        std::slice::from_ref(&request),
        "e77-cancel-replaced-uv",
    );
    assert_ne!(actual.hdr, original.hdr);
    let mut fresh = data::renderer(context, &changed, &assets, config);
    let expected = capture::draw(&mut fresh, context, &[request], "e77-cancel-replaced-fresh");
    capture::equal(&actual, &expected);
    drop(fresh);
    wait(context);
    let current = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_specular_owners();
    assert_ne!(current[0].1.allocation_identity(), old_identity);
    drop(current);
    drop(renderer);
    wait(context);
    assert!(
        scene_ledger.used_bytes() > old_bytes && textures.used_bytes() > 0,
        "旧实际Spec BG仍持全部共享银行与纹理票据"
    );
    drop(held);
    wait(context);
    assert_eq!(
        scene_ledger.used_bytes(),
        old_bytes,
        "其余旧资源已退，只有显式观察的128B owner存活"
    );
    assert_eq!(textures.used_bytes(), 0);
    assert_eq!(target.used_bytes(), 0);
    drop(cold);
    wait(context);
    assert_eq!(scene_ledger.used_bytes(), 0);
    early_budget(context, &scene, &assets);
    cancel_no_render(context, &scene, &assets);
}
fn early_budget(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut config = data::config(
        SpecularAaMode::GeometricAndTexture,
        false,
        SceneMsaaMode::Disabled,
    );
    config.scene_optional_pipeline_limit = 0;
    let mut renderer = data::renderer(context, scene, assets, config);
    context
        .submit_frame(capture::commands(&mut renderer, context, &[]).unwrap())
        .unwrap();
    wait(context);
    let old = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_specular_owners();
    let ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let target = renderer.scene.target_budget.clone();
    let fees = (ledger.used_bytes(), target.used_bytes());
    let mut request = data::request();
    request.auxiliary_outputs = CanvasAuxiliaryOutputs::NONE;
    assert!(matches!(
        capture::commands(&mut renderer, context, &[request]),
        Err(CanvasRenderError::SceneProgramBudgetExceeded { .. })
    ));
    assert_eq!((ledger.used_bytes(), target.used_bytes()), fees);
    assert_eq!(renderer.scene.pipelines.specular_pipeline_count(), 0);
    assert_eq!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_specular_owners()[0]
            .1
            .allocation_identity(),
        old[0].1.allocation_identity()
    );
    drop(old);
    drop(renderer);
    wait(context);
    assert_eq!(ledger.used_bytes(), 0);
    assert_eq!(target.used_bytes(), 0);
}
fn cancel_no_render(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let config = data::config(
        SpecularAaMode::GeometricAndTexture,
        false,
        SceneMsaaMode::Disabled,
    );
    let mut renderer = data::renderer(context, scene, assets, config);
    let cancelled = capture::commands(&mut renderer, context, &[]).unwrap();
    let old = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_specular_owners();
    let identity = old[0].1.allocation_identity();
    let bytes = old[0].0.size();
    let ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let textures = renderer.scene.resident_texture_budget.clone();
    let target = renderer.scene.target_budget.clone();
    drop(cancelled);
    let mut changed = scene.clone();
    changed.objects[0]
        .material
        .inline_textures
        .specular
        .as_mut()
        .unwrap()
        .coordinates
        .color
        .as_mut()
        .unwrap()
        .offset[0] += 0.25;
    renderer.set_scene(&changed);
    let request = data::request();
    let actual = capture::draw(
        &mut renderer,
        context,
        std::slice::from_ref(&request),
        "e77-cancel-norender-recovery",
    );
    let mut fresh = data::renderer(context, &changed, assets, config);
    let expected = capture::draw(&mut fresh, context, &[request], "e77-cancel-norender-fresh");
    capture::equal(&actual, &expected);
    drop(fresh);
    wait(context);
    assert_ne!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_specular_owners()[0]
            .1
            .allocation_identity(),
        identity
    );
    let before = ledger.used_bytes();
    drop(old);
    wait(context);
    assert_eq!(
        before - ledger.used_bytes(),
        bytes,
        "唯一最后旧128B观察者退款恰按实际descriptor"
    );
    drop(renderer);
    wait(context);
    assert_eq!(
        (
            ledger.used_bytes(),
            textures.used_bytes(),
            target.used_bytes()
        ),
        (0, 0, 0)
    );
}
