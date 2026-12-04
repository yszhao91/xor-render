//! 一次综合内核混合Delta、NoRender Copy、真正取消及坏Some原子失败。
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
    fixture::reference(
        actual,
        ctx,
        scene,
        assets,
        &mixed,
        "e72-pair-and-delta-fresh",
    );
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
    fixture::reference(
        actual,
        ctx,
        scene,
        assets,
        &rendered,
        "e72-pair-norender-fresh",
    );
    drop(directories);
    f::settle(actual, ctx);
    let accounts = Ledgers::new(actual);
    let used = accounts.used();
    let old = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
    let mut invalid = assets.clone();
    invalid.normal_statistics[0].texture_revision += 1;
    actual.set_assets(&invalid);
    assert!(matches!(
        f::encode(actual, ctx, true),
        Err(crate::canvas_wgpu::CanvasRenderError::InvalidTextureEncoding { .. })
    ));
    assert_eq!(accounts.used(), used);
    assert!(actual.texture_residency_dirty);
    let now = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
    for (a, b) in old.iter().zip(&now) {
        assert_eq!(a.0, b.0);
        assert!(a.1.same_allocation(&b.1));
    }
    drop((old, now));
    fixture::replace(assets, 5);
    actual.set_assets(assets);
    let cancelled = f::encode(actual, ctx, true).unwrap();
    drop(cancelled);
    assert!(actual.material_texture_residency_status().pending);
    let recovered = f::draw(actual, ctx);
    assert!(
        actual.diagnostics().scene_mesh_rebuilt,
        "不绕过AuthoritativeRebuild"
    );
    fixture::reference(
        actual,
        ctx,
        scene,
        assets,
        &recovered,
        "e72-pair-cancel-fresh",
    );
    observation::pair(actual, ctx, assets, "e72-pair-recovery-upload");
    f::settle(actual, ctx);
    accounts.save("e72-pair-recovery-ledgers");
}
