//! 多Canvas裁剪、后处理单采样链、CAD直接Tone及宿主既有UI保持。
use super::{fixture::*, *};

#[test]
#[ignore = "真实GPU：场景4×与Bloom/FXAA单采样消费者、clipped CAD及外部UI共同生产合同"]
fn msaa4x_clipped_views_post_chain_and_cad_keep_host_ui_and_single_sample_consumers() {
    let context = context();
    let requests = [
        request(
            "MSAA左",
            PhysicalCanvasRect::new(1, 7, 31, 49),
            RenderCanvasProfile::Scene3D,
        ),
        request(
            "MSAA右",
            PhysicalCanvasRect::new(32, 7, 31, 17),
            RenderCanvasProfile::Game,
        ),
        request(
            "MSAA裁剪CAD",
            PhysicalCanvasRect::new(1, 60, 99, 8),
            RenderCanvasProfile::Cad,
        ),
    ];
    for (bloom, aa) in [
        (false, SpatialAaMode::Disabled),
        (false, SpatialAaMode::Fxaa),
        (true, SpatialAaMode::Fxaa),
    ] {
        let config = ProductionRendererConfig {
            spatial_aa: aa,
            bloom: crate::production::BloomConfig {
                enabled: bloom,
                ..Default::default()
            },
            ..config(SceneMsaaMode::Msaa4x, u64::MAX)
        };
        let mut combined = renderer(&context, config, 1);
        combined.set_display_style(CanvasDisplayStyle::ShadedEdges);
        let actual = capture(&mut combined, &context, &requests);
        for (slot, request) in requests.iter().enumerate() {
            let mut separate = renderer(&context, config, 1);
            separate.set_display_style(CanvasDisplayStyle::ShadedEdges);
            let reference = capture(&mut separate, &context, std::slice::from_ref(request));
            let rect = request.rect.clipped(64, 64).unwrap();
            for y in rect.y..rect.y + rect.height {
                for x in rect.x..rect.x + rect.width {
                    let index = (y as usize * 64 + x as usize) * 4;
                    assert_eq!(
                        &actual.output[index..index + 4],
                        &reference.output[index..index + 4],
                        "4×+{bloom}/{aa:?} 视口{slot}裁剪或相邻画布影响"
                    );
                }
            }
            if request.profile == RenderCanvasProfile::Cad && !bloom && aa == SpatialAaMode::Fxaa {
                let mut unfiltered = renderer(
                    &context,
                    ProductionRendererConfig {
                        spatial_aa: SpatialAaMode::Disabled,
                        ..config
                    },
                    1,
                );
                unfiltered.set_display_style(CanvasDisplayStyle::ShadedEdges);
                let original = capture(&mut unfiltered, &context, std::slice::from_ref(request));
                assert_eq!(
                    reference.output, original.output,
                    "CAD不得通过8位FXAA中间附件"
                );
            }
        }
        let clear = &actual.output[..4];
        assert_eq!(clear[3], 64);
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
                    &actual.output[index..index + 4],
                    clear,
                    "4×场景不能覆盖Canvas外宿主UI"
                );
            }
        }
        let targets = combined.scene.targets.as_ref().unwrap();
        let shadow = combined.scene.shadow_families.family_for_view(0);
        for view in [
            &targets.hdr,
            &targets.bloom_a,
            &targets.bloom_b,
            shadow.view,
        ] {
            assert_eq!(view.texture().sample_count(), 1);
        }
        if let Some(view) = &targets.perceptual {
            assert_eq!(view.texture().sample_count(), 1);
        }
        assert_eq!(targets.depth.texture().sample_count(), 4);
        save(
            &format!("msaa4x-views-bloom{bloom}-{aa:?}"),
            &combined,
            &context,
            &actual,
        );
    }
}
