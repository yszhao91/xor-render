//! 不经任何中间submit/readback的唯一Pending直接取消，真实权威恢复保accepted质量。
use super::super::{fixture as f, *};

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mut config: ProductionRendererConfig,
) {
    let old = super::super::owners::Owners::new(actual, assets);
    let mut newer = assets.clone();
    for texture in &mut newer.textures {
        texture.revision += 1;
        for mip in &mut texture.mips {
            let mut bytes = mip.rgba8.to_vec();
            for pixel in bytes.as_chunks_mut::<4>().0 {
                pixel[0] = pixel[0].saturating_add(9);
            }
            mip.rgba8 = bytes.into();
        }
    }
    actual.set_assets(&newer);
    let pending = f::encode(actual, context, true).unwrap();
    // 此处不得插入GPU observer，它会submit别的encoder并混淆全取消。
    drop(pending);
    assert!(actual.material_texture_residency_status().pending);
    let restored = f::draw(actual, context);
    let accepted = actual.material_texture_residency_status().accepted;
    assert_eq!(accepted, MaterialTextureResidencyPolicy::MaxDimension(129));
    assert!(!actual.material_texture_residency_status().pending);
    for ((texture, lease), asset) in old.textures.iter().zip(&newer.textures) {
        let new = actual
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_asset_texture_with_resource(&asset.key);
        assert_ne!(texture, &new.0, "全取消的实际Texture重建");
        assert!(!lease.same_allocation(&new.1));
    }
    let firsts = f::firsts(&newer, 129);
    super::super::payload::verify(actual, context, &newer, firsts, "e52-life-recovery-tail");
    config.material_texture_residency = accepted;
    let mut fresh = f::renderer(context, scene, &newer, config);
    let expected = f::draw(&mut fresh, context);
    f::equal("e52-life-recovery-fresh", &restored, &expected);
    let (mut reference, views) = f::reference(
        context,
        scene,
        &newer,
        config,
        firsts,
        &actual.scene.pipelines,
    );
    f::equal(
        "e52-life-recovery-fullview",
        &restored,
        &f::draw(&mut reference, context),
    );
    f::save("e52-life-recovery", actual, &restored);
    drop((fresh, reference, views, old));
}
