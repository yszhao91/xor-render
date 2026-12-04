//! 混合Delta、仅Copy的NoRender和真正全取消；恢复仍走既有完整权威恢复。
use super::{fixture as f, owners::Directories, *};
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
) {
    let directories = Directories::new(actual);
    assets.textures[0] = data::texture(3, [40, 80, 230, 255]);
    scene.objects[0].material.inline_surface.emissive_strength = 0.6;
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
    directories.same(actual, false); // 数值Delta可必要COW表行，几何/边界/producer目录仍复用。
    assert!(actual.diagnostics().uploaded_material_parameter_bytes > 0);
    f::reference(
        actual,
        ctx,
        scene,
        assets,
        &mixed,
        "e70-texture-and-delta-fresh",
    );
    drop(directories);
    f::settle(actual, ctx);

    let stable = Directories::new(actual);
    assets.textures[0] = data::texture(4, [170, 60, 180, 255]);
    actual.replace_assets(assets.clone());
    assert!(!actual.assets_dirty && actual.texture_residency_dirty);
    let copied = f::encode(actual, ctx, false).unwrap();
    stable.same(actual, true);
    assert!(
        !actual.texture_residency_dirty,
        "Copy-only成功编码接受版本，guard仍保未提交费用"
    );
    copied.submit(ctx);
    let rendered = f::draw(actual, ctx);
    stable.same(actual, true);
    f::reference(
        actual,
        ctx,
        scene,
        assets,
        &rendered,
        "e70-norender-then-render",
    );
    drop(stable);
    f::settle(actual, ctx);

    assets.textures[0] = data::texture(5, [180, 150, 35, 255]);
    actual.replace_assets(assets.clone());
    let cancelled = f::encode(actual, ctx, true).unwrap();
    // 无读回或另一submit插入：丢弃唯一新命令是实际取消，不伪造GPU完成。
    drop(cancelled);
    assert!(actual.material_texture_residency_status().pending);
    let recovered = f::draw(actual, ctx);
    assert!(!actual.material_texture_residency_status().pending);
    assert!(
        actual.diagnostics().scene_mesh_rebuilt,
        "取消不绕过既有AuthoritativeRebuild"
    );
    f::reference(
        actual,
        ctx,
        scene,
        assets,
        &recovered,
        "e70-cancel-authoritative-fresh",
    );
    f::settle(actual, ctx);
}
