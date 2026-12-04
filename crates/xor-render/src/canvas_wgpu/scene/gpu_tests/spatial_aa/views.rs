//! 每Canvas边界独立于相邻画布；CAD直接Tone和宿主既有UI逐字节保持。
use super::{fixture::*, *};

#[test]
#[ignore = "真实GPU：非零原点/不同纵横比相邻Canvas隔离、clippedCAD细线与宿主UI bitexact"]
fn fxaa_taps_stay_in_each_clipped_canvas_and_cad_bypasses_filtering() {
    let (device, queue) = device(false);
    let requests = [
        request(
            "AA左侧",
            PhysicalCanvasRect::new(1, 7, 31, 49),
            RenderCanvasProfile::Scene3D,
        ),
        request(
            "AA右侧",
            PhysicalCanvasRect::new(32, 7, 31, 17),
            RenderCanvasProfile::Game,
        ),
        request(
            "CAD裁剪细线",
            PhysicalCanvasRect::new(1, 60, 99, 8),
            RenderCanvasProfile::Cad,
        ),
    ];
    for bloom in [false, true] {
        let mut merged = renderer_with_bloom(&device, SpatialAaMode::Fxaa, u64::MAX, bloom);
        merged.set_display_style(CanvasDisplayStyle::ShadedEdges);
        let combined = capture(&mut merged, &device, &queue, &requests);
        for (slot, request) in requests.iter().enumerate() {
            let mode = if request.profile == RenderCanvasProfile::Cad && !bloom {
                SpatialAaMode::Disabled
            } else {
                SpatialAaMode::Fxaa
            };
            let mut separate = renderer_with_bloom(&device, mode, u64::MAX, bloom);
            separate.set_display_style(CanvasDisplayStyle::ShadedEdges);
            let reference = capture(
                &mut separate,
                &device,
                &queue,
                std::slice::from_ref(request),
            );
            let rect = request.rect.clipped(64, 64).unwrap();
            for y in rect.y..rect.y + rect.height {
                for x in rect.x..rect.x + rect.width {
                    let index = (y as usize * 64 + x as usize) * 4;
                    assert_eq!(
                        &combined[index..index + 4],
                        &reference[index..index + 4],
                        "视口{slot}({x},{y})相邻采样/CAD直通发生变化"
                    );
                }
            }
            super::super::image::save(
                &format!("aa-view-{slot}-bloom{bloom}-independent"),
                "rgba",
                &reference,
            );
        }
        let existing_ui = &combined[0..4];
        assert_eq!(existing_ui[3], 64);
        for y in 0..64_u32 {
            for x in 0..64_u32 {
                if requests
                    .iter()
                    .filter_map(|r| r.rect.clipped(64, 64))
                    .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
                {
                    continue;
                }
                let index = (y as usize * 64 + x as usize) * 4;
                assert_eq!(
                    &combined[index..index + 4],
                    existing_ui,
                    "AA不得改写Canvas之外已有UI"
                );
            }
        }
        save(&format!("aa-views-cad-ui-bloom{bloom}"), &merged, &combined);
    }
}
