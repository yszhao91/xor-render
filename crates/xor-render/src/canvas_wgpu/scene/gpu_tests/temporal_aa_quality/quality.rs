//! 8相位以实际提交推进；独立8×GPU栅格box参考和CAD原字节不靠历史公式自证。
use super::*;

#[test]
#[ignore = "真实GPU：TAA候选HDR八相位品质、独立8×GPU参考及混合CAD严格原图"]
fn production_temporal_aa_candidate_improves_static_edges_without_changing_cad() {
    let context = fixture::context();
    let (scene, assets) = geometry::data(false);
    let requests = fixture::requests(1, true);
    let game = requests[0].rect;
    let cad = requests[1].rect;
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let prefix = format!("e69-quality-s{}", samples.sample_count());
        let mut high = fixture::renderer(&context, &scene, &assets, samples, false);
        let high = capture::draw(
            &mut high,
            &context,
            EXTENT.map(|v| v * SCALE),
            &fixture::requests(SCALE, true),
            &format!("{prefix}-gpu8x"),
        );
        let reference = oracle::downsample(&high);
        let mut plain = fixture::renderer(&context, &scene, &assets, samples, false);
        let plain = capture::draw(
            &mut plain,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-disabled"),
        );
        let mut actual = fixture::renderer(&context, &scene, &assets, samples, true);
        let mut metrics = Vec::new();
        let mut current_total = 0.;
        let mut taa_total = 0.;
        let mut actual_history_changes = 0;
        for phase in 0..8 {
            let frame = capture::draw(
                &mut actual,
                &context,
                EXTENT,
                &requests,
                &format!("{prefix}-phase-{phase}"),
            );
            if phase == 0 {
                assert_eq!(
                    frame.candidate, frame.current,
                    "首帧无历史必须精确保current"
                );
            }
            actual_history_changes += usize::from(
                oracle::rect_bytes(&frame.candidate, game, 8)
                    != oracle::rect_bytes(&frame.current, game, 8),
            );
            assert_eq!(
                oracle::rect_bytes(&frame.candidate, cad, 8),
                oracle::rect_bytes(&frame.current, cad, 8),
                "CAD候选必须为当前HDR逐字节直通"
            );
            assert_eq!(
                oracle::rect_bytes(&frame.candidate, cad, 8),
                oracle::rect_bytes(&plain.current, cad, 8),
                "混合帧CAD不得抖动或累计，与原Disabled生产入口严格相同"
            );
            assert_eq!(
                oracle::rect_bytes(&frame.rgba, cad, 4),
                oracle::rect_bytes(&plain.rgba, cad, 4),
                "唯一Tone来源切换不能改变CAD最终RGBA"
            );
            let current_error = oracle::error(&frame.current, &reference, game);
            let taa_error = oracle::error(&frame.candidate, &reference, game);
            current_total += current_error;
            taa_total += taa_error;
            metrics.push(
                serde_json::json!({"phase":phase,"submitted":frame.submission,
                "current_mae_hdr":current_error,"candidate_mae_hdr":taa_error}),
            );
        }
        evidence::json(
            &format!("{prefix}-metrics"),
            serde_json::json!({
            "phases":metrics,"reference_scale":SCALE,"samples":samples.sample_count(),
            "current_mean_mae_hdr":current_total / 8.,"candidate_mean_mae_hdr":taa_total / 8.,
            "history_changed_frames":actual_history_changes,
            "scope":"有限静态细线/棋盘的独立GPU图像正确性与误差；不是FPS或完整TAA生产质量"}),
        );
        assert!(
            actual_history_changes > 0,
            "必须真实消费提交历史，不能current-only冒充TAA"
        );
        assert!(
            taa_total < current_total,
            "八相位候选应比同相位current更接近独立8×GPU面积参考"
        );
    }
}
