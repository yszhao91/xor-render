use super::*;

#[test]
#[ignore = "真实GPU：逐槽零误差mixed lit/unlit及Opaque/Mask、mirror/双面原source与人工几何Color/HDR"]
fn public_multisubmesh_mixed_eligibility_matches_explicit_geometry() {
    let (device, queue) = device(false);
    let request = fixture::views()[0].clone();
    for case in fixtures::CASES {
        let assets = fixtures::assets(case, false);
        oracle::geometry(&assets);
        let mut renderer = fixture::renderer(
            &device,
            &fixtures::scene(case, false),
            &assets,
            fixture::config(),
        );
        for (name, style) in [
            ("surface", CanvasDisplayStyle::Shaded),
            ("edges", CanvasDisplayStyle::ShadedEdges),
        ] {
            renderer.set_display_style(style);
            let label = format!("lod-boundary-mixed-{}-{name}", case.label);
            let actual = capture::draw(
                &mut renderer,
                &device,
                &queue,
                std::slice::from_ref(&request),
            );
            capture::save(&format!("{label}-before-gates"), &actual);
            let facts = capture::facts(&renderer, &device, &queue, &format!("{label}-facts"));
            oracle::routes(&facts, 0, 2);
            let expected = fixtures::reference(
                &device,
                &queue,
                case,
                &assets,
                std::slice::from_ref(&request),
                style,
            );
            capture::full_equal(&label, &actual, &expected);
            // 边线覆盖本就可以盖住小矩形内部；纯表面帧负责两色非零覆盖硬合同。
            if style == CanvasDisplayStyle::Shaded {
                oracle::colors(&actual);
            }
            assert!(renderer.diagnostics().work.indirect_indexed_draw_calls > 0);
        }
    }
}
