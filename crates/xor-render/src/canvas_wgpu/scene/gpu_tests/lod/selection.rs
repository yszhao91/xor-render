//! 两个非零NPOT实际view分别选层，源域Args和真实tri/edge画面与人工选层参考一致。
use super::*;

#[test]
#[ignore = "真实GPU：公开LOD近远/裁剪双view实际选择、source域Args及人工几何Color/HDR"]
fn public_lod_near_far_and_clipped_views_match_explicit_geometry() {
    let (device, queue) = device(false);
    let scene = fixture::scene();
    let assets = fixture::assets();
    let views = fixture::views();
    let margins = oracle::screen_margins();
    super::super::image::save(
        "lod-selection-f64-inputs",
        "json",
        serde_json::to_string_pretty(&margins).unwrap().as_bytes(),
    );
    let mut renderer = fixture::renderer(&device, &scene, &assets, fixture::config());
    for (phase, style) in [
        ("shaded", CanvasDisplayStyle::Shaded),
        ("edges", CanvasDisplayStyle::ShadedEdges),
    ] {
        renderer.set_display_style(style);
        let actual = capture::draw(&mut renderer, &device, &queue, &views);
        capture::save(&format!("lod-{phase}-actual"), &actual);
        let facts = capture::facts(&renderer, &device, &queue, &format!("lod-{phase}-actual"));
        oracle::selection(&facts, 0, &[0, 1]);
        // 冷历史进入门为0.8T；小view近来源的保守X界约.409px，仍保留base。
        oracle::selection(&facts, 1, &[0, 1]);
        for (view, levels, rect) in [(0, [0, 1], [0, 0, 61, 65]), (1, [0, 1], [66, 3, 31, 23])] {
            let mut config = fixture::config();
            config.gpu_mesh_lod = false;
            let mut reference =
                fixture::renderer(&device, &fixture::manual(&scene, &levels), &assets, config);
            reference.set_display_style(style);
            let expected = capture::draw(&mut reference, &device, &queue, &[views[view].clone()]);
            oracle::crop_equal(&format!("lod-{phase}-view{view}"), &actual, &expected, rect);
        }
        assert!(
            actual
                .hdr
                .as_chunks::<8>()
                .0
                .iter()
                .filter(|p| p[..6].iter().any(|v| *v != 0))
                .count()
                > 16
        );
        assert!(renderer.diagnostics().work.indirect_indexed_draw_calls > 0);
    }
}
