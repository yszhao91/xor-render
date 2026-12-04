//! 阴影视角使用自身足迹：端点完全相同，非端点对独立Opaque深度参考作面积统计。
use super::fixture;
#[test]
#[ignore = "真实GPU：AreaHash真实ShadowMap端点与独立Opaque参考，半覆盖保面积与深度"]
fn production_mask_area_probability_real_shadow_own_view_footprint() {
    let context = super::super::shared_surface::fixture::context(false);
    let (mut opaque, mut assets) = fixture::source(255);
    opaque.objects[0].material.inline_surface.mask_coverage =
        xor_asset::MaterialMaskCoverage::HardCutoff;
    opaque.objects[0].material.inline_surface.alpha_mode =
        crate::production::RenderAlphaMode::Opaque;
    opaque.objects[0].material.inline_textures = Default::default();
    assets.textures.clear();
    let mut reference = fixture::renderer(&context, &opaque, &assets, 0);
    fixture::draw(&mut reference, &context, &opaque, "area-shadow-opaque");
    let depth =
        super::super::mirrored_reference::shadow(&reference, context.device(), context.queue());
    for alpha in [0, 128, 255] {
        let (scene, bank) = fixture::source(alpha);
        let mut r = fixture::renderer(&context, &scene, &bank, 0);
        fixture::draw(
            &mut r,
            &context,
            &scene,
            &format!("area-shadow-{alpha}-prepare"),
        );
        let actual =
            super::super::mirrored_reference::shadow(&r, context.device(), context.queue());
        let mut samples = 0;
        let mut kept = 0;
        for (a, b) in actual
            .as_chunks::<4>()
            .0
            .iter()
            .zip(depth.as_chunks::<4>().0)
        {
            let a = f32::from_le_bytes(*a);
            let b = f32::from_le_bytes(*b);
            if b < 1. {
                samples += 1;
                if a < 1. {
                    kept += 1;
                    assert_eq!(a, b, "Hash只改覆盖，不改变存活阴影深度");
                }
            } else {
                assert_eq!(a, b);
            }
        }
        assert!(samples > 300, "需要真实足够的阴影覆盖像素");
        if alpha == 0 {
            assert_eq!(kept, 0);
        } else if alpha == 255 {
            assert_eq!(actual, depth);
        } else {
            let p = f64::from(alpha) / 255.;
            let expected = samples as f64 * p;
            assert!(
                (kept as f64 - expected).abs() <= 5. * (expected * (1. - p)).sqrt() + 2.,
                "阴影视角自身面积概率{kept}/{samples}"
            );
        }
    }
}
