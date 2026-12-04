//! 独立作者深度闭式golden与真实遮挡；不以生产矩阵生成预期值。
use super::*;
#[test]
#[ignore = "真实GPU：近远端点、Depth32标准量化对照与生产Reverse分辨率/正确遮挡，1×4×"]
fn reverse_z_production_depth_resolves_distant_surfaces_and_author_clip_endpoints() {
    let context = surface::fixture::context(false);
    let standard = standard_probe::read(&context);
    let (n, f) = (f64::from(fixture::NEAR), f64::from(fixture::FAR));
    let standard_golden = fixture::DISTANCES.map(|distance| {
        let z = f64::from(distance);
        (f * (z - n) / ((f - n) * z)) as f32
    });
    assert_eq!(
        standard_golden[0].to_bits(),
        standard_golden[1].to_bits(),
        "独立f64标准投影在Depth32舍入后无法区分这两面"
    );
    // 实际GPU投影的中间乘除还会引入舍入；不把偶然相差一ULP当成可靠几何分辨率。
    for (actual, golden) in standard.into_iter().zip(standard_golden) {
        assert!(actual > 0.0 && actual < 1.0);
        assert!((actual - golden).abs() <= (golden.next_up() - golden) * 4.0);
    }
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let mut renderer = fixture::renderer(&context, samples);
        let mut depths = Vec::new();
        let mut frames = Vec::new();
        for distance in fixture::DISTANCES {
            let captured = fixture::capture(
                &mut renderer,
                &context,
                &fixture::scene(&[distance]),
                &format!("e67-reverse-single-{}-{distance}", samples.sample_count()),
            );
            let actual = fixture::depth(&captured);
            let (n, f, s) = (
                f64::from(fixture::NEAR),
                f64::from(fixture::FAR),
                f64::from(distance),
            );
            let expected = (n * f / ((f - n) * s) - n / (f - n)) as f32;
            let bound = (expected.next_up() - expected) * 8.0;
            assert!(
                (actual - expected).abs() <= bound,
                "actual={actual} expected={expected} bound={bound}"
            );
            assert_eq!(
                captured.1[0].0.depth_convention,
                CanvasDepthConvention::ReverseZeroToOne
            );
            assert!(captured
                .2
                .iter()
                .all(|hit| hit.object_id.as_deref() == Some("near-surface")));
            depths.push(actual);
            frames.push(captured);
        }
        assert!(
            depths[0] > depths[1],
            "实际Reverse Depth32及R32解析必须区分且近面更大"
        );
        let combined = fixture::capture(
            &mut renderer,
            &context,
            &fixture::scene(&fixture::DISTANCES),
            &format!("e67-reverse-overlap-{}", samples.sample_count()),
        );
        assert_eq!(
            combined.0, frames[0].0,
            "原主颜色必须与近面单独渲染严格相同"
        );
        assert_eq!(fixture::depth(&combined), depths[0]);
        assert!(combined
            .2
            .iter()
            .all(|hit| hit.object_id.as_deref() == Some("near-surface")));
        for (distance, expected_depth) in [(fixture::NEAR, 1.0), (fixture::FAR, 0.0)] {
            let captured = fixture::capture(
                &mut renderer,
                &context,
                &fixture::scene(&[distance]),
                &format!("e67-reverse-endpoint-{}-{distance}", samples.sample_count()),
            );
            assert_eq!(fixture::depth(&captured), expected_depth);
            assert!(
                captured
                    .2
                    .iter()
                    .all(|hit| hit.object_id.as_deref() == Some("near-surface")),
                "合法far0仍须有真实ID覆盖"
            );
            let pixel =
                (fixture::EXTENT[1] / 2 * fixture::EXTENT[0] + fixture::EXTENT[0] / 2) as usize;
            assert!(captured.1[0].2[pixel][3] > 0.0);
        }
        let evidence = serde_json::json!({"samples":samples.sample_count(),"author_near":fixture::NEAR,"author_far":fixture::FAR,"distances":fixture::DISTANCES,"standard_actual_depth32":standard,"standard_independent_f64_rounded":standard_golden,"standard_golden_same_bits":true,"standard_actual_same_bits":standard[0].to_bits()==standard[1].to_bits(),"standard_actual_correct_order":standard[0]<standard[1],"production_reverse_actual_depth":depths,"reverse_distinct":true,"scope":"固定夹具/当前真实设备的深度量化和图像正确性；标准实际中间舍入可产生不可靠一ULP差异，不推通用精度倍数/FPS或正交收益"});
        super::super::image::save(
            &format!("e67-reverse-precision-{}", samples.sample_count()),
            "json",
            &serde_json::to_vec_pretty(&evidence).unwrap(),
        );
    }
}
