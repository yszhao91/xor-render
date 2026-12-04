//! 独立解析光照对照整张内域、两法线隔离与完整默认图；不以截图亮度当物理正确性。
use super::*;
pub(super) fn verify(context: &Arc<GpuContext>) {
    let tilted = Some([230, 128, 190, 255]);
    let cases = [
        fixture::Case {
            roughness: 0.04,
            ..Default::default()
        },
        fixture::Case {
            base_normal: tilted,
            ..Default::default()
        },
        fixture::Case {
            base_normal: tilted,
            data: true,
            roughness: 0.7,
            light: [0.6, 0., 0.8],
            ..Default::default()
        },
        fixture::Case {
            base_normal: tilted,
            coat_normal: Some([77, 171, 221, 255]),
            normal_scale: -2.,
            data: true,
            roughness: 0.7,
            light: [-0.6, 0., 0.8],
            ..Default::default()
        },
        // Scale0只归零XY；作者Z负时不能被误强制成正几何法线。
        fixture::Case {
            coat_normal: Some([128, 128, 0, 255]),
            normal_scale: 0.,
            ..Default::default()
        },
        fixture::Case {
            base_normal: tilted,
            data: true,
            factor: 0.,
            ..Default::default()
        },
    ];
    for (index, case) in cases.into_iter().enumerate() {
        let (scene, assets) = fixture::scene(case);
        let mut renderer = fixture::renderer(context, &scene, &assets);
        let actual = capture::draw(&mut renderer, context, &format!("e75-reference-{index}"));
        let expected = oracle::expected(&case);
        let mut worst = [0.0_f64; 3];
        for y in 8..24 {
            for x in 8..24 {
                let pixel = ((y * EXTENT[0] + x) * 8) as usize;
                for channel in 0..3 {
                    let offset = pixel + channel * 2;
                    let observed = oracle::half(u16::from_le_bytes([
                        actual.hdr[offset],
                        actual.hdr[offset + 1],
                    ]));
                    let [low, high] = oracle::interval(expected[channel]);
                    assert!(
                        observed.is_finite() && (low..=high).contains(&observed),
                        "E75 case={index} pixel={x},{y} c={channel} actual={observed}, f64={} half=[{low},{high}]",
                        expected[channel]
                    );
                    worst[channel] = worst[channel].max((observed - expected[channel]).abs());
                }
            }
        }
        let report = serde_json::json!({"case":format!("{case:?}"),"expected_hdr":expected,
            "worst_abs_error":worst,"pixels":256,"scope":"有限常量平面/Direct与发光，不是完整品质/FPS"});
        super::super::image::save(
            &format!("e75-reference-{index}"),
            "json",
            &serde_json::to_vec_pretty(&report).unwrap(),
        );
        if case.factor == 0. {
            let mut no_layer = scene.clone();
            no_layer.objects[0].material.inline_surface.clearcoat = None;
            no_layer.objects[0].material.inline_textures.clearcoat = None;
            let mut reference = fixture::renderer(context, &no_layer, &assets);
            let reference =
                capture::draw(&mut reference, context, "e75-reference-factor0-original");
            assert_eq!(actual, reference, "因子0必须走完整原颜色/表面路径");
        }
    }
}
