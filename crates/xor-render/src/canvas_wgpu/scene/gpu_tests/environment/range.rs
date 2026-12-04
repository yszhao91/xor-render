//! 合法源/强度上界并不意味着HDR附件无损；按既有1/64与65504上界验收。
use super::*;

#[test]
#[ignore = "真实GPU：65504源与强度产生HDR存储截亮，有限域与1/64只编码一次"]
fn maximum_legal_radiance_and_intensity_report_attachment_clamping() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([65504.0; 3]), 1);
    let (mut scene, assets) = fixtures::scene(&asset);
    scene.objects[0].material.inline_surface.base_color = [1.0; 4];
    scene.objects[0].material.inline_surface.metallic = 0.0;
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let mut report = Vec::new();
    for intensity in [1.0_f32, 65504.0, 0.0] {
        scene.environment.intensity = intensity;
        renderer.set_scene(&scene);
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        let label = format!("e36-HDR-storage-intensity{intensity}");
        support::save_frame(&label, &actual);
        let scene_linear = support::center(&actual);
        let unclamped = 65504.0 * f64::from(intensity);
        let expected = unclamped.min(65504.0 * 64.0);
        for value in scene_linear {
            let tolerance = expected * gates::CONSTANT_RELATIVE
                + 2.0 * capture::half_ulp(expected / 64.0) * 64.0;
            assert!(
                (value - expected).abs() <= tolerance,
                "合法输入HDR存储限制必须显式发生"
            );
        }
        report.push(serde_json::json!({"intensity":intensity,"source":65504,"unclamped_scene_linear":unclamped,"stored_scene_linear":scene_linear,"attachment_scene_linear_limit":65504*64,"clamped":unclamped>65504.0*64.0}));
    }
    support::save_report(
        "e36-HDR-storage-range-report",
        serde_json::json!({"arbitrary_radiance_lossless":false,"cases":report}),
    );
}
