//! 完整整数层的热Delta/FullSnapshot、历史资格、旧命令和全取消实际恢复。
use super::lifecycle_support as support;
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate, CanvasProjection};

#[test]
#[ignore = "真实GPU：Meta32热写/无重建、mask切换冷历史、延迟旧读者字节与取消后权威恢复"]
fn data_layers_metadata_delta_mask_history_and_cancellation_use_actual_buffers() {
    let context = fixture::context(false);
    let (mut scene, assets) = fixture::data();
    scene.objects.truncate(1);
    scene.objects[0].position = [0.0; 3];
    scene.objects[0].scale = [1.0; 3];
    scene.camera.as_mut().unwrap().projection = CanvasProjection::Orthographic {
        vertical_size: 5.0,
        near: 0.1,
        far: 100.0,
    };
    fixture::mask(&mut scene, 1);
    let config = ProductionRendererConfig {
        gpu_spatial_visibility: true,
        mesh_lod_screen_error_pixels: 2.5,
        ..fixture::config()
    };
    let mut actual = fixture::renderer(&context, &scene, &assets, config);
    let initial = fixture::draw(&mut actual, &context);
    fixture::save("layers-life-initial", &actual, &initial);
    let owners = support::Owners::new(&actual);
    let (selected, _, _, _) = support::state(&actual, &context, "layers-life-initial");
    assert_eq!(selected[0], 1, "作者误差65*.125/5=1.625进入粗层");
    let before = support::metadata(&actual, &context, "layers-life-meta-initial");
    let base_revision = actual.scene_revision();
    actual
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "near".into(),
                layers: Some(CanvasLayerMask::NONE),
                ..Default::default()
            }],
        })
        .unwrap();
    let hidden = fixture::draw(&mut actual, &context);
    fixture::save("layers-life-delta-hidden", &actual, &hidden);
    support::assert_layers_only(&actual);
    owners.assert_same(&actual);
    let after = support::metadata(&actual, &context, "layers-life-meta-hidden");
    let mut expected = before.clone();
    expected[4] = 0;
    assert_eq!(after, expected, "只有实际32B对象行layer_data.x变化");
    let (selected, history, params, stride) =
        support::state(&actual, &context, "layers-life-delta-hidden");
    assert_eq!(selected[0], 0);
    assert_eq!(
        support::history_row(&history, &params, stride, 1, 0),
        &[0; 8]
    );
    scene.objects[0].layers = CanvasLayerMask::from_bits(1 << 31);
    actual.set_scene(&scene);
    fixture::draw(&mut actual, &context);
    support::assert_layers_only(&actual);
    owners.assert_same(&actual);
    let full = support::metadata(&actual, &context, "layers-life-full-high");
    expected[4] = 1 << 31;
    assert_eq!(full, expected, "FullSnapshot同样只更新对象Meta32");

    drop(owners);
    let restored = super::lifecycle_history::masks(&mut actual, &context, &mut scene);
    super::lifecycle_versions::verify(&mut actual, &context, &scene, &assets, config, &restored);
}
