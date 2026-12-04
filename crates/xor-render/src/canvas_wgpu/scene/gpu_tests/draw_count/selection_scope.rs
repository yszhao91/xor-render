//! 付费Count不是本view有效结果；同源交互Delta可再次开启Scene边线消费者。
use super::{fixture as f, observation as o, *};
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    prefix: &str,
) {
    let owners = o::Owners::new(actual);
    actual.set_display_style(CanvasDisplayStyle::Wireframe);
    scene.objects[1].selected = true;
    let revision = actual.scene_revision();
    actual
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: scene.objects[1].id.clone(),
                selected: Some(true),
                ..Default::default()
            }],
        })
        .unwrap();
    let views = data::views(scene, [1, 2]);
    let image = f::draw(actual, context, &views);
    let mut fixed = f::renderer(
        context,
        scene,
        assets,
        f::config(actual.scene.lod_enabled, false),
        true,
    );
    fixed.set_display_style(CanvasDisplayStyle::Wireframe);
    let reference = f::draw(&mut fixed, context, &views);
    f::equal(
        &format!("{prefix}-selected-mixed-direct"),
        &image,
        &reference,
    );
    owners.same(actual);
    assert!(
        !actual.scene.draw_count_active_views[0],
        "Scene混色有序边线不能借旧Count"
    );
    let mixed = actual.diagnostics().clone();
    let revision = actual.scene_revision();
    let updates = scene
        .objects
        .iter_mut()
        .map(|object| {
            object.selected = true;
            CanvasInstanceUpdate {
                object_id: object.id.clone(),
                selected: Some(true),
                ..Default::default()
            }
        })
        .collect();
    actual
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates,
        })
        .unwrap();
    // 同帧future tone/highlight来自Delta；主目录/页/14BG不应靠Full重建恢复。
    let image = f::draw(actual, context, &data::views(scene, [1, 2]));
    let mut fixed = f::renderer(
        context,
        scene,
        assets,
        f::config(actual.scene.lod_enabled, false),
        true,
    );
    fixed.set_display_style(CanvasDisplayStyle::Wireframe);
    let reference = f::draw(&mut fixed, context, &data::views(scene, [1, 2]));
    f::equal(
        &format!("{prefix}-selected-all-edge-count"),
        &image,
        &reference,
    );
    owners.same(actual);
    assert!(!actual.diagnostics().scene_mesh_rebuilt);
    assert_eq!(actual.diagnostics().uploaded_bounds_bytes, 0);
    if let Some(count) = o::count(actual) {
        assert!(actual.scene.draw_count_active_views[..2].iter().all(|v| *v));
        let source = o::source(actual);
        let args = f::words(context, &source.0, &format!("{prefix}-selected-source"));
        super::packed::verify(
            count,
            context,
            &args,
            &actual.scene.draw_count_active_views,
            &format!("{prefix}-selected-packed"),
        );
    }
    f::json(
        &format!("{prefix}-selection-consumers"),
        serde_json::json!({"mixed_actual":mixed,
        "uniform_selected_actual":actual.diagnostics(),"actual_count_views":actual.scene.draw_count_active_views,
        "claim":"同source交互变化、每view实际active门禁；非CPU目录模拟GPU有效"}),
    );
    // 恢复后面的layer取消合同继续用Shaded，不改变已提交selection authority。
    actual.set_display_style(CanvasDisplayStyle::Shaded);
}
