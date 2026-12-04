//! 四资源族、Count/Attributes4×、真实三槽与Ready E/Charlie的主图消费。
use super::*;
pub(super) fn check(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = fixture::data(payload);
    let mut renderer = fixture::renderer(context, &scene, &assets, false, SceneMsaaMode::Disabled);
    let actual = fixture::ready(&mut renderer, context, "e80-main-full", false);
    let mut off = scene.clone();
    off.objects[0]
        .material
        .inline_surface
        .sheen
        .as_mut()
        .unwrap()
        .color = [0.; 3];
    off.objects[0]
        .material
        .inline_surface
        .anisotropy
        .as_mut()
        .unwrap()
        .strength = 0.;
    renderer.set_scene(&off);
    let disabled = capture::draw(&mut renderer, context, &fixture::request(), "e80-main-zero");
    assert_ne!(actual.hdr, disabled.hdr);
    assert_eq!(
        actual.normal, disabled.normal,
        "Surface明确仍是base N/roughness"
    );
    let mut absent = off.clone();
    absent.objects[0].material.inline_surface.anisotropy = None;
    absent.objects[0].material.inline_surface.sheen = None;
    absent.objects[0].material.inline_textures.anisotropy = None;
    absent.objects[0].material.inline_textures.sheen = None;
    renderer.set_scene(&absent);
    let absent = capture::draw(
        &mut renderer,
        context,
        &fixture::request(),
        "e80-main-absent",
    );
    capture::equal(&disabled, &absent);
    let mut visible = fixture::renderer(context, &scene, &assets, true, SceneMsaaMode::Disabled);
    let counted = fixture::ready(&mut visible, context, "e80-main-count", false);
    capture::equal(&actual, &counted);
    assert!(visible.scene.draw_count_active_views[0]);
    assert!(
        visible
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls
            > 0,
        "两个真实primitive自然满足Count资格，不能只生成Visible PSO"
    );
    let mut mixed = off.clone();
    let mut active = scene.objects[0].clone();
    active.id = "layer-mixed-positive".into();
    mixed.objects.push(active);
    visible.set_scene(&mixed);
    let mixed = capture::draw(
        &mut visible,
        context,
        &fixture::request(),
        "e80-main-storage-mixed",
    );
    assert!(visible
        .scene
        .mesh
        .batches
        .iter()
        .all(|b| b.instances.end - b.instances.start == 2));
    capture::equal(&actual, &mixed);
    ibl(context, &scene, &assets);
}
fn ibl(context: &Arc<GpuContext>, source: &CanvasSceneSnapshot, original: &RenderAssetSnapshot) {
    let mut scene = source.clone();
    let mut assets = original.clone();
    scene.lights.clear();
    let payload = xor_asset::importers::environment::EnvironmentPayload::from_rgba32f(
        8,
        4,
        vec![[1., 0.5, 0.25, 1.]; 32].into(),
        Default::default(),
    )
    .unwrap();
    let environment =
        crate::production::RenderEnvironmentAsset::from_payload("e80-layer-hdr", "E80", 1, payload)
            .unwrap();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(environment.asset_key().clone());
    assets.environments.push(environment);
    let mut renderer = fixture::renderer(context, &scene, &assets, false, SceneMsaaMode::Disabled);
    let actual = fixture::ready(&mut renderer, context, "e80-main-charlie-ibl", true);
    assert!(renderer.diagnostics().environment.ready);
    let snapshot = renderer.scene.environment.sheen_binding_snapshot().unwrap();
    assert!(snapshot.ready);
    assert_eq!(snapshot.energy.texture.width(), 128);
    assert_eq!(snapshot.cube.texture.mip_level_count(), 8);
    scene.objects[0]
        .material
        .inline_surface
        .sheen
        .as_mut()
        .unwrap()
        .color = [0.; 3];
    renderer.set_scene(&scene);
    let off = capture::draw(
        &mut renderer,
        context,
        &fixture::request(),
        "e80-main-charlie-off",
    );
    assert_ne!(
        actual.hdr, off.hdr,
        "无直接灯时Sheen必须实际消费独立Charlie+E，不能借主GGX假代替"
    );
    assert_eq!(actual.normal, off.normal);
}
pub(super) fn attributes(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = fixture::data(payload);
    let mut renderer = fixture::renderer(context, &scene, &assets, false, SceneMsaaMode::Msaa4x);
    let actual = fixture::ready(&mut renderer, context, "e80-main-attributes4x", false);
    assert!(!renderer.scene.pipelines.storage_instances);
    let mut off = scene.clone();
    off.objects[0]
        .material
        .inline_surface
        .sheen
        .as_mut()
        .unwrap()
        .color = [0.; 3];
    off.objects[0]
        .material
        .inline_surface
        .anisotropy
        .as_mut()
        .unwrap()
        .strength = 0.;
    renderer.set_scene(&off);
    let disabled = capture::draw(
        &mut renderer,
        context,
        &fixture::request(),
        "e80-main-attributes4x-zero",
    );
    assert_eq!(actual.normal, disabled.normal);
    assert_ne!(actual.hdr, disabled.hdr);
}
pub(super) fn weak(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = fixture::data(payload);
    let mut renderer = fixture::renderer(context, &scene, &assets, false, SceneMsaaMode::Disabled);
    let scene_budget = renderer.scene.instance_buffers.resource_budget().clone();
    let target = renderer.scene.target_budget.clone();
    let fees = (scene_budget.used_bytes(), target.used_bytes());
    assert!(
        lifecycle::encode(&mut renderer, context, &[fixture::request()]).is_err(),
        "显式12采样限额不能默丢双统计或三槽"
    );
    assert!(renderer.scene.materials.is_none());
    assert_eq!(renderer.scene.pipelines.main_layer_pipeline_count(), 0);
    assert_eq!(
        (scene_budget.used_bytes(), target.used_bytes()),
        fees,
        "拒绝保构造期Scene/Post及表种子实际费用，不假定构造零分配"
    );
}
