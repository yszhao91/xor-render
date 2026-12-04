//! 一个合同覆盖真实稀疏写、NoRender重放、COW旧命令和全取消权威恢复。
use super::{fixture as f, *};
mod attributes;
mod budget;
mod cancellation;
mod owners;
mod versions;

#[test]
#[ignore = "真实GPU：光照层Meta32/Attrs144、Light64 patch、11LOD/14BG稳定及旧owner/全取消/预算"]
fn light_layers_hot_delta_old_owners_and_recovery_are_actual() {
    let context = f::context(false);
    let (mut scene, assets) = input();
    let config = ProductionRendererConfig {
        gpu_mesh_lod: true,
        gpu_local_lights: true,
        gpu_local_light_depth: true,
        mesh_lod_screen_error_pixels: 2.5,
        ..f::config()
    };
    let mut actual = f::renderer(&context, &scene, &assets, config);
    let initial = f::draw(&mut actual, &context);
    f::save("e51-life-initial", &actual, &initial);
    let owners = owners::Owners::new(&actual);
    let selected = f::words(
        &context,
        actual.scene.lod.as_ref().unwrap().test_outputs()[0],
        "e51-life-selected-before",
    );
    assert_eq!(selected[0], 1, "作者64*.125/5=1.6px粗层合法");
    let history = f::words(
        &context,
        actual.scene.lod.as_ref().unwrap().test_history(),
        "e51-life-history-before",
    );
    let before = f::words(&context, &owners.tables[3].0, "e51-life-meta-before");
    scene.objects[0].lighting_layers = CanvasLayerMask::NONE;
    delta(&mut actual, &scene.objects[0]);
    let canceled = f::encode(&mut actual, &context).unwrap();
    assert_hot(&actual, 32);
    super::super::image::save("e51-life-object-hot-encoded", "json", &serde_json::to_vec_pretty(&serde_json::json!({"phase":"actual Meta32 Delta encode; next NoRender submit replays the real Copy", "diagnostics":actual.diagnostics()})).unwrap());
    owners.assert_same(&actual);
    let replay = super::super::scene_msaa::fixture::encode(
        &mut actual,
        &context,
        f::EXTENT,
        &[],
        1,
        true,
        false,
    )
    .unwrap();
    replay.submit(&context);
    assert_eq!(
        f::words(
            &context,
            actual.scene.lod.as_ref().unwrap().test_history(),
            "e51-life-norender-history"
        ),
        history,
        "NoRender只能重放Copy，不执行Select历史"
    );
    let mut expected = before;
    expected[5] = 0;
    assert_eq!(
        f::words(&context, &owners.tables[3].0, "e51-life-norender-meta"),
        expected,
        "真实NoRender重放完整Meta32只变lighting y"
    );
    drop(canceled);
    let changed = f::draw(&mut actual, &context);
    f::save("e51-life-object-hot-completed", &actual, &changed);
    owners.assert_same(&actual);
    assert_eq!(
        f::words(
            &context,
            actual.scene.lod.as_ref().unwrap().test_outputs()[0],
            "e51-life-selected-after"
        ),
        selected,
        "受光变化不改可见LOD等级"
    );
    let returned_history = f::words(
        &context,
        actual.scene.lod.as_ref().unwrap().test_history(),
        "e51-life-history-after",
    );
    // NoRender空requests删除CPU view identity；返回同id获新token，不是每帧epoch。
    // GPU此前全字节不变；此处仅单source活行的view.x按真实plan合同+1。
    assert_eq!(history[6], 1);
    assert_eq!(history[7], 0);
    let mut expected_history = history.clone();
    expected_history[4] = expected_history[4].checked_add(1).unwrap();
    assert_eq!(
        returned_history, expected_history,
        "只有已删除后重建view的token改变，其余全部history字节保持"
    );
    let (params, _) = actual.scene.lod.as_ref().unwrap().test_history_params();
    let parameters = f::words(&context, params, "e51-life-returned-params");
    assert_eq!(
        &parameters[52..56],
        &[0, returned_history[4], returned_history[5], 1],
        "actual224B参数与实际history token/valid同源"
    );
    super::super::image::save("e51-life-history-returned", "json", &serde_json::to_vec_pretty(&serde_json::json!({"expected_words":expected_history,"actual_words":returned_history,"token_reason":"empty NoRender request removes CPU view identity; next request recreates it"})).unwrap());
    assert_ne!(initial.hdr, changed.hdr, "membershipNONE确实移除直接受光");
    fresh(
        &context,
        &scene,
        &assets,
        config,
        &changed,
        "e51-life-object-delta",
    );

    scene.objects[0].lighting_layers = CanvasLayerMask::from_bits(1 << 31);
    delta(&mut actual, &scene.objects[0]);
    f::draw(&mut actual, &context);
    let stable_history = f::words(
        &context,
        actual.scene.lod.as_ref().unwrap().test_history(),
        "e51-life-history-lighting-stable-after",
    );
    assert_eq!(
        stable_history, returned_history,
        "下一纯lighting Delta不删除view；完整GPU history连token也不变"
    );
    owners.assert_same(&actual);
    let prior_rows = f::words(&context, &owners.light.0, "e51-life-light-before");
    scene.lights[5].illumination_mask = CanvasLayerMask::NONE;
    actual.set_scene(&scene);
    let patched = f::draw(&mut actual, &context);
    owners.assert_same(&actual);
    assert_eq!(actual.diagnostics().local_lighting.uploaded_light_bytes, 64);
    assert_hot(&actual, 0);
    f::save("e51-life-light64-hot", &actual, &patched);
    let mut expected = prior_rows;
    expected[4 * 16 + 12] = 0;
    assert_eq!(
        f::words(&context, &owners.light.0, "e51-life-light-after"),
        expected,
        "同容量mask-only完整64B行，只改作者illum整数"
    );
    super::clusters::rows(&actual, &context, &scene, "e51-life-patched");
    fresh(
        &context,
        &scene,
        &assets,
        config,
        &patched,
        "e51-life-lamp-patch",
    );
    drop(owners);
    versions::verify(&mut actual, &context, &mut scene, &assets, config, &patched);
    cancellation::verify(&mut actual, &context, &mut scene, &assets, config);
    budget::verify(&context);
    attributes::verify();
}
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::data_layers::fixture::data();
    scene.objects.truncate(1);
    scene.objects[0].position = [0.0; 3];
    scene.objects[0].scale = [1.0; 3];
    scene.objects[0].lighting_layers = CanvasLayerMask::from_bits(1 << 31);
    scene.objects[0].material.inline_surface.emissive_strength = 0.0;
    scene.camera.as_mut().unwrap().projection = CanvasProjection::Orthographic {
        vertical_size: 5.0,
        near: 0.1,
        far: 100.0,
    };
    scene.lights = f::data().0.lights;
    for index in 5..7 {
        let mut light = scene.lights[1].clone();
        light.id = format!("life-lamp-{index}");
        light.illumination_mask = CanvasLayerMask::from_bits(1 << 31);
        scene.lights.push(light);
    }
    (scene, assets)
}
pub(super) fn delta(renderer: &mut WgpuCanvasRenderer, object: &CanvasSceneObject) {
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: object.id.clone(),
                lighting_layers: Some(object.lighting_layers),
                ..Default::default()
            }],
        })
        .unwrap();
}
pub(super) fn assert_hot(renderer: &WgpuCanvasRenderer, bytes: u64) {
    let d = renderer.diagnostics();
    assert_eq!(d.uploaded_instance_bytes, bytes);
    assert_eq!(
        d.uploaded_vertex_bytes
            + d.uploaded_index_bytes
            + d.uploaded_bounds_bytes
            + d.uploaded_material_parameter_bytes,
        0
    );
    assert!(!d.scene_mesh_rebuilt);
    assert!(!d.scene_bounds_rebuilt);
    assert!(!d.spatial.tree_rebuilt);
    assert_eq!(d.spatial.uploaded_node_bytes, 0);
}
pub(super) fn fresh(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    actual: &f::Capture,
    label: &str,
) {
    let mut reference = f::renderer(context, scene, assets, config);
    let expected = f::draw(&mut reference, context);
    f::equal(label, actual, &expected);
}
