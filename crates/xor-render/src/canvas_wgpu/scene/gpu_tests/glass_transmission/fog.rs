//! 真实薄玻璃必须恰好传递已雾化opaque背景，不能二次衰减或除近零T。
use super::*;
#[test]
#[ignore = "真实GPU：解析雾与原IOR1薄玻璃同色散射补偿"]
fn analytic_height_fog_actual_thin_glass_preserves_fogged_background() {
    let context = super::super::shared_surface::fixture::context(false);
    let (mut scene, assets) = fixture::data();
    let config = fixture::config(SceneMsaaMode::Disabled, SpecularAaMode::Disabled);
    for distance in [3., 0.05] {
        scene.environment.fog = Some(crate::canvas_scene::CanvasHeightFog {
            color_linear: [2., 4., 8.],
            attenuation_distance_m: distance,
            height_falloff_per_m: 0.,
            ..Default::default()
        });
        let mut background = scene.clone();
        background.objects.remove(0);
        let mut reference = fixture::renderer(&context, &background, &assets, config);
        let expected = capture::draw(
            &mut reference,
            &context,
            &[fixture::request()],
            &format!("fog-glass-{distance}-background"),
        );
        let mut actual = fixture::renderer(&context, &scene, &assets, config);
        let observed = capture::draw(
            &mut actual,
            &context,
            &[fixture::request()],
            &format!("fog-glass-{distance}-thin"),
        );
        let actual = capture::center(&observed.hdr);
        let reference = capture::center(&expected.hdr);
        for axis in 0..3 {
            assert!(
                (actual[axis] - reference[axis]).abs()
                    <= reference[axis].abs() * 2_f64.powi(-9) + 2_f64.powi(-23),
                "distance={distance} channel={axis} actual={actual:?} reference={reference:?}"
            );
        }
        assert_eq!(observed.normal.len(), expected.normal.len());
    }
}
