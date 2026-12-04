//! 两个真实窗口独立消费混合日志；拒绝前不发布任何对象或环境状态。
use super::*;
use crate::canvas_scene::{
    CanvasInstanceUpdate, CanvasSceneChangeLog, CanvasSceneEnvironmentUpdate,
};
use crate::canvas_wgpu::CanvasSceneSync;
use crate::production::{RenderAssetSnapshot, RenderEnvironmentAsset};

#[test]
#[ignore = "真实GPU：混合日志原子拒绝/双窗口重试/环境独立dirty和未选中源Copy0"]
fn mixed_source_log_is_atomic_and_keeps_environment_updates_independent() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(8, fixtures::Field::Direction, 1);
    let (mut scene, mut assets) = fixtures::scene(&asset);
    let mut windows = [
        support::renderer(&device, &scene, &assets, support::config()),
        support::renderer(&device, &scene, &assets, support::config()),
    ];
    let mut log = CanvasSceneChangeLog::default();
    log.record_full();
    for (window, renderer) in windows.iter_mut().enumerate() {
        assert_eq!(
            renderer.sync_scene(&scene, &log).unwrap(),
            CanvasSceneSync::Full
        );
        draw_compare(
            renderer,
            &device,
            &queue,
            &scene,
            &assets,
            &format!("e36-log-window{window}-initial"),
        );
        state::settle(renderer, &device, &queue);
        assert!(renderer.scene.environment.stats().ready);
    }
    assert_eq!(windows[0].source_cursor, windows[1].source_cursor);
    let before = windows.each_ref().map(|renderer| {
        (
            renderer.scene_revision,
            renderer.source_cursor,
            renderer.scene_snapshot.clone(),
            renderer.object_indices.clone(),
            renderer.pending_instances.clone(),
            dirty(renderer),
            state::Frozen::new(renderer),
        )
    });
    scene.objects[0].position[0] += 0.125;
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: scene.objects[0].id.clone(),
        position: Some(scene.objects[0].position),
        ..Default::default()
    }]);
    scene.environment.intensity = f32::NAN;
    log.record_environment(CanvasSceneEnvironmentUpdate {
        environment: scene.environment.clone(),
    });
    for (renderer, before) in windows.iter_mut().zip(&before) {
        assert!(renderer.sync_scene(&scene, &log).is_err());
        assert_eq!(renderer.scene_revision, before.0);
        assert_eq!(renderer.source_cursor, before.1);
        assert_eq!(renderer.scene_snapshot, before.2);
        assert_eq!(renderer.object_indices, before.3);
        assert_eq!(renderer.pending_instances, before.4);
        assert_eq!(dirty(renderer), before.5);
        before.6.assert_unchanged(renderer);
    }
    drop(before); // 配对观察票据在后续生命周期断言前退还。
    scene.environment.intensity = 2.0;
    log.record_environment(CanvasSceneEnvironmentUpdate {
        environment: scene.environment.clone(),
    });
    for (window, renderer) in windows.iter_mut().enumerate() {
        assert_eq!(
            renderer.sync_scene(&scene, &log).unwrap(),
            CanvasSceneSync::Incremental {
                objects: 1,
                environment: true,
            }
        );
        assert_eq!(renderer.scene_snapshot, scene);
        assert_eq!(
            renderer.source_cursor,
            Some((log.cursor(), renderer.scene_revision))
        );
        assert!(renderer.pending_instances.contains(&0));
        assert!(!renderer.environment_source_dirty && renderer.environment_params_dirty);
        draw_compare(
            renderer,
            &device,
            &queue,
            &scene,
            &assets,
            &format!("e36-log-window{window}-retry"),
        );
        assert!(renderer.diagnostics().uploaded_instance_bytes > 0);
        assert!(!renderer.diagnostics().environment.cook_required);
        assert_eq!(renderer.diagnostics().environment.params_uploaded_bytes, 64);
        state::settle(renderer, &device, &queue);
    }
    scene.environment.intensity = 3.0;
    log.record_environment(CanvasSceneEnvironmentUpdate {
        environment: scene.environment.clone(),
    });
    for (window, renderer) in windows.iter_mut().enumerate() {
        let pointer = renderer.scene_snapshot.objects.as_ptr();
        let frozen = state::Frozen::new(renderer);
        assert_eq!(
            renderer.sync_scene(&scene, &log).unwrap(),
            CanvasSceneSync::Incremental {
                objects: 0,
                environment: true,
            }
        );
        assert_eq!(renderer.scene_snapshot.objects.as_ptr(), pointer);
        assert!(renderer.pending_instances.is_empty());
        assert_eq!(dirty(renderer), [false, false, false, false, true]);
        draw_compare(
            renderer,
            &device,
            &queue,
            &scene,
            &assets,
            &format!("e36-log-window{window}-scalar"),
        );
        assert_ordinary_uploads_zero(renderer);
        assert_eq!(renderer.diagnostics().environment.params_uploaded_bytes, 64);
        assert!(!renderer.diagnostics().environment.cook_required);
        assert_eq!(renderer.diagnostics().environment.source_uploaded_bytes, 0);
        assert_eq!(renderer.diagnostics().environment.bindings_created, 0);
        frozen.assert_unchanged(renderer);
        drop(frozen);
        state::settle(renderer, &device, &queue);
    }
    let renderer = &mut windows[0];
    for revision in [1, 2] {
        let frozen = state::Frozen::new(renderer);
        assets.environments = vec![asset.clone(), unselected(revision)];
        assert!(renderer
            .set_environment_assets(assets.environments.clone())
            .unwrap());
        assert_eq!(dirty(renderer), [false; 5]);
        draw_compare(
            renderer,
            &device,
            &queue,
            &scene,
            &assets,
            &format!("e36-log-unselected-revision{revision}"),
        );
        assert_ordinary_uploads_zero(renderer);
        assert_eq!(renderer.diagnostics().environment.params_uploaded_bytes, 0);
        assert_eq!(renderer.diagnostics().environment.source_uploaded_bytes, 0);
        assert_eq!(renderer.diagnostics().environment.bindings_created, 0);
        assert!(!renderer.diagnostics().environment.cook_required);
        frozen.assert_unchanged(renderer);
        drop(frozen);
        state::settle(renderer, &device, &queue);
    }
    assets.environments[0] = fixtures::analytic(8, fixtures::Field::Constant([2.0; 3]), 2);
    assert!(renderer
        .set_environment_assets(assets.environments.clone())
        .unwrap());
    assert_eq!(dirty(renderer), [false, false, false, true, false]);
    assert!(renderer.pending_instances.is_empty());
    draw_compare(
        renderer,
        &device,
        &queue,
        &scene,
        &assets,
        "e36-log-selected-source",
    );
    assert_ordinary_uploads_zero(renderer);
    assert!(renderer.diagnostics().environment.cook_required);
    assert_eq!(
        renderer.diagnostics().environment.source_uploaded_bytes,
        8 * 4 * 8
    );
    support::save_report(
        "e36-log-transaction",
        serde_json::json!({
            "windows": 2, "invalid_mixed_batch_atomic": true,
            "independent_retry": true, "scalar_cook": false,
            "unselected_source_copy_bytes": 0, "selected_source_ordinary_assets_dirty": false,
            "observation": "真实生产HDR与同配置fresh逐字节对照；逻辑资源容量不是VRAM"
        }),
    );
}

fn dirty(renderer: &WgpuCanvasRenderer) -> [bool; 5] {
    [
        renderer.scene_dirty,
        renderer.lighting_dirty,
        renderer.assets_dirty,
        renderer.environment_source_dirty,
        renderer.environment_params_dirty,
    ]
}

fn assert_ordinary_uploads_zero(renderer: &WgpuCanvasRenderer) {
    let d = renderer.diagnostics();
    assert!(!d.scene_mesh_rebuilt && !d.scene_lighting_updated);
    assert_eq!(
        d.uploaded_vertex_bytes + d.uploaded_index_bytes + d.uploaded_instance_bytes,
        0
    );
    assert_eq!(
        d.uploaded_material_parameter_bytes + d.copied_material_parameter_bytes,
        0
    );
    assert_eq!(d.local_lighting.uploaded_light_bytes, 0);
    assert_eq!(d.material_bind_groups_created, 0);
}

fn draw_compare(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    label: &str,
) {
    let actual = support::frame::encode(renderer, device, queue, [64, 64])
        .unwrap()
        .submit(device, queue);
    let expected = state::fresh(device, queue, scene, assets, support::config());
    support::save_frame(label, &actual);
    support::save_frame(&format!("{label}-fresh"), &expected);
    assert_eq!(actual, expected);
}

fn unselected(revision: u64) -> RenderEnvironmentAsset {
    use xor_asset::importers::environment::{EnvironmentMetadata, EnvironmentPayload};
    let payload = EnvironmentPayload::from_rgba32f(
        8,
        4,
        vec![[revision as f32, 0.2, 0.3, 1.0]; 32].into(),
        EnvironmentMetadata::default(),
    )
    .unwrap();
    RenderEnvironmentAsset::from_payload("e36-fixture", "unselected", revision, payload).unwrap()
}
