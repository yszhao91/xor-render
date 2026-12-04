//! 只改变原normal来源；NoRender保原事务语义，真取消必须走权威重建。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};
pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
) {
    let directories = Directories::new(actual);
    fixture::replace(assets, 3);
    scene.objects[0].material.inline_surface.roughness = 0.4;
    actual.set_assets(assets);
    let revision = actual.scene_revision();
    actual
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: scene.objects[0].id.clone(),
                material_surface: Some(scene.objects[0].material.inline_surface.clone()),
                ..Default::default()
            }],
        })
        .unwrap();
    let mixed = f::draw(actual, ctx);
    f::no_geometry_upload(actual, false);
    directories.same(actual, false);
    fixture::reference(actual, ctx, scene, assets, &mixed, "e73-tail-and-delta");
    drop(directories);
    f::settle(actual, ctx);
    let directories = Directories::new(actual);
    fixture::replace(assets, 4);
    actual.set_assets(assets);
    let copied = f::encode(actual, ctx, false).unwrap();
    directories.same(actual, true);
    copied.submit(ctx);
    let rendered = f::draw(actual, ctx);
    directories.same(actual, true);
    fixture::reference(actual, ctx, scene, assets, &rendered, "e73-tail-norender");
    observation::tail(actual, ctx, assets, "e73-tail-norender-upload");
    drop(directories);
    f::settle(actual, ctx);
    let accounts = Ledgers::new(actual);
    let environment_budget = actual.scene.environment.test_budget();
    let used = (accounts.used(), environment_budget.used_bytes());
    let old = TextureReaders::new(actual);
    let mut invalid = assets.clone();
    invalid.normal_statistics[0].texture_revision += 1;
    actual.set_assets(&invalid);
    assert!(matches!(
        f::encode(actual, ctx, true),
        Err(crate::canvas_wgpu::CanvasRenderError::InvalidTextureEncoding { .. })
    ));
    assert_eq!((accounts.used(), environment_budget.used_bytes()), used);
    assert!(actual.texture_residency_dirty);
    old.same(actual);
    drop(old);
    fixture::replace(assets, 5);
    actual.set_assets(assets);
    let cancelled = f::encode(actual, ctx, true).unwrap();
    // 此窗口没有submit/readback；丢弃真实新命令而不是伪造GPU完成。
    drop(cancelled);
    assert!(actual.material_texture_residency_status().pending);
    let recovered = f::draw(actual, ctx);
    assert!(
        actual.diagnostics().scene_mesh_rebuilt,
        "保留AuthoritativeRebuild"
    );
    fixture::reference(actual, ctx, scene, assets, &recovered, "e73-tail-cancel");
    observation::tail(actual, ctx, assets, "e73-tail-recovery-upload");
    f::settle(actual, ctx);
    accounts.save("e73-recovery-ledgers");
}
