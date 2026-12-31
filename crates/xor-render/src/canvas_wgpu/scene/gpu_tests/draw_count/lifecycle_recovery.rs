//! 唯一真实层Delta直接取消；不得穿插提交/读回而把全取消变成已有journal完成。
use super::{fixture as f, lifecycle_support as s, observation as o, *};
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate, CanvasLayerMask};
use crate::canvas_wgpu::scene::gpu_tests::instance_storage::META_BYTES;

pub(super) fn verify(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    label: &str,
) -> f::Capture {
    s::settle(renderer, context);
    let old = o::Owners::new(renderer);
    let args = f::words(context, &old.source.0, &format!("{label}-old-args-before"));
    let count = old.read_count(context, &format!("{label}-old-count-before"));
    scene.objects[1].layers = CanvasLayerMask::NONE;
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: scene.objects[1].id.clone(),
                layers: Some(CanvasLayerMask::NONE),
                ..Default::default()
            }],
        })
        .unwrap();
    let canceled = f::encode(renderer, context, &data::views(scene, [3, 3])).unwrap();
    old.same(renderer);
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, META_BYTES);
    assert_eq!(renderer.diagnostics().uploaded_bounds_bytes, 0);
    // 从这里到Drop之间没有第二Pending、queue.submit或GPU观察器。
    drop(canceled);
    assert!(renderer.upload_pool.scene_recovery_pending());
    let recovered = f::draw(renderer, context, &data::views(scene, [3, 3]));
    old.replaced(renderer);
    assert!(!renderer.upload_pool.scene_recovery_pending());
    assert_eq!(
        f::words(context, &old.source.0, &format!("{label}-old-args-after")),
        args,
        "取消Compute不得写旧source原参数"
    );
    assert_eq!(
        old.read_count(context, &format!("{label}-old-count-after")),
        count,
        "取消Classify/Scan/Scatter没有执行，七Buffer保留原完整bytes"
    );
    let mut fixed = f::renderer(
        context,
        scene,
        assets,
        f::config(renderer.scene.lod_enabled, false),
        true,
    );
    let reference = f::draw(&mut fixed, context, &data::views(scene, [3, 3]));
    f::equal(label, &recovered, &reference);
    // 恢复identity scope是新域；strict图像及packed五word仍按自身新实际source核验。
    if let Some(count) = o::count(renderer) {
        let source = o::source(renderer);
        let raw = f::words(context, &source.0, &format!("{label}-new-source"));
        super::packed::verify(
            count,
            context,
            &raw,
            &renderer.scene.draw_count_active_views,
            &format!("{label}-new-count"),
        );
    }
    f::json(
        &format!("{label}-diagnostics"),
        serde_json::json!({"actual_diagnostics":renderer.diagnostics(),
        "actual_pending":renderer.upload_pool.scene_recovery_pending(),"actual_source_owner_changed":true,
        "claim":"旧全Copy取消后权威恢复；非CPU模拟取消"}),
    );
    recovered
}
