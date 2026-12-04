//! 独立f64屏幕界与原source集合；不复制GPU interval/scan算法作为oracle。
use super::*;

pub(super) fn selection(facts: &capture::Facts, view: usize, expected: &[u32]) {
    assert!(
        facts.active[view],
        "LOD必须实际参与本帧主图而非仅存在Buffer"
    );
    let count = facts.sources.len();
    assert_eq!(
        &facts.selected[view * count..view * count + count],
        expected
    );
    assert_eq!(facts.sources, ["near", "far"]);
    for (index, bin) in facts.bins.iter().enumerate() {
        let draws: Vec<u32> = (bin[6]..bin[6] + bin[1] - bin[0])
            .filter(|draw| expected[*draw as usize] == bin[7])
            .collect();
        let offset = (view * facts.bins.len() * 2 + index) * 5;
        assert_eq!(
            &facts.args[offset..offset + 5],
            &[bin[3], draws.len() as u32, bin[2], 0, 0]
        );
        let edge = offset + facts.bins.len() * 5;
        assert_eq!(
            &facts.args[edge..edge + 5],
            &[bin[5], draws.len() as u32, bin[4], 0, 0]
        );
        let first = view * facts.candidate_count as usize + bin[0] as usize;
        assert_eq!(&facts.visible[first..first + draws.len()], draws);
    }
}

pub(super) fn screen_margins() -> serde_json::Value {
    let f = 1.0 / (std::f64::consts::PI / 6.0).tan();
    let e = 0.125 * 0.4;
    // 近来源纯Y扰动已有>.5px；远来源与小视图按整个误差球的投影导数上界仍<.5px。
    let near_witness = 65.0 * 0.5 * f * e / 3.0;
    let bound = |h: f64, d: f64, x: f64| h * 0.5 * f * e * (d + x + 0.4) / (d * d);
    let far_bound = bound(65.0, 20.0, 3.0);
    let small_near_bound = bound(23.0, 3.0, 0.3);
    assert!(near_witness > 0.8 && far_bound < 0.2 && small_near_bound < 0.45);
    // 固定对角scale、对称透视与此AABB的解析X界；远离f32舍入边界。
    // 新进入门.4更紧，cold会保留base；原.5质量硬门与原viewport均保持。
    assert!(small_near_bound > 0.4 && small_near_bound < 0.5);
    serde_json::json!({"declared_local_error":0.125,"world_error":e,"threshold":0.5,
        "enter_threshold":0.4,"small_near_cold_level":0,
        "near65_witness_pixels":near_witness,"far65_bound_pixels":far_bound,
        "near23_bound_pixels":small_near_bound,"claim":"独立几何f64输入裕量，非GPU实测误差或M0证书"})
}

pub(super) fn crop_equal(
    label: &str,
    actual: &frame::Capture,
    expected: &frame::Capture,
    rect: [u32; 4],
) {
    capture::save(label, actual);
    capture::save(&format!("{label}-reference"), expected);
    let [x, y, w, h] = rect;
    for (a, b, stride) in [
        (&actual.output, &expected.output, 4_usize),
        (&actual.hdr, &expected.hdr, 8),
    ] {
        assert_eq!(a.len(), b.len());
        for row in y..y + h {
            let first = (row as usize * capture::EXTENT[0] as usize + x as usize) * stride;
            let end = first + w as usize * stride;
            assert_eq!(
                &a[first..end],
                &b[first..end],
                "{label} 原clipped rect实际第{row}行不同"
            );
        }
    }
}
