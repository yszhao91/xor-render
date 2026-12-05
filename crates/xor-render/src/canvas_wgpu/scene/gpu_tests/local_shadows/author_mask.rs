//! 纯UV作者遮罩的Point/Spot生产验收；oracle只切几何，不求值被测Shader。
use super::*;
#[path = "author_mask_fixture.rs"]
mod fixture;
#[path = "author_mask_lifecycle.rs"]
mod lifecycle;

#[test]
#[ignore = "真实GPU：作者UV硬遮罩七层Point/Spot、隐藏caster、两数据入口/风动与暖PSO"]
fn author_hard_mask_point_spot_matches_cut_geometry_and_warm_pipeline_owners() {
    for attributes in [false, true] {
        let context = super::super::data_layers::fixture::context(attributes);
        for wind in [false, true] {
            for (name, mask, crop) in [
                ("no-mask", None, Some(-1.0)),
                ("full", Some("1.0"), Some(-1.0)),
                ("empty", Some("0.0"), None),
                ("half", Some("step(0.5, uv().x)"), Some(0.0)),
            ] {
                let label = format!("author-local-mask-{name}-attrs-{attributes}-wind-{wind}");
                let (source, assets) = fixture::actual(mask, wind);
                let (reference, reference_assets) = fixture::reference(crop, wind);
                let mut actual = f::renderer(&context, &source, &assets, attributes, 128 << 20);
                let first = f::draw(&mut actual, &context);
                let depth = fixture::depth(&actual, &context, &format!("{label}-actual"));
                let shadow_slots = actual
                    .scene
                    .pipelines
                    .author_programs
                    .test_shadow_family_count();
                assert_eq!(
                    shadow_slots,
                    if mask.is_none() {
                        0
                    } else if attributes {
                        1
                    } else {
                        2
                    },
                    "仅实际caster/数据入口收费；未连接mask不新增任何影子PSO"
                );
                let mut oracle = f::renderer(
                    &context,
                    &reference,
                    &reference_assets,
                    attributes,
                    128 << 20,
                );
                let expected = f::draw(&mut oracle, &context);
                let expected_depth =
                    fixture::depth(&oracle, &context, &format!("{label}-geometry-oracle"));
                assert_eq!(
                    depth, expected_depth,
                    "七层真实生产atlas必须与独立裁切几何逐位相同"
                );
                assert_eq!(
                    first.hdr, expected.hdr,
                    "作者Mask必须真实改变Point/Spot接收面"
                );
                if crop.is_some() {
                    assert!(depth[5].iter().any(|v| *v < 1.0), "Point -Z必须实际投影");
                    assert!(depth[6].iter().any(|v| *v < 1.0), "Spot必须实际投影");
                } else {
                    assert!(
                        depth.iter().flatten().all(|v| *v == 1.0),
                        "空遮罩不能留下几何投影"
                    );
                }
                let counter = actual.scene.pipelines.author_programs.counter.clone();
                let live = counter.live();
                let warm = f::draw(&mut actual, &context);
                assert_eq!(warm.hdr, first.hdr);
                assert_eq!(
                    actual.diagnostics().scene_programs.frame_created_pipelines,
                    0
                );
                assert_eq!(counter.live(), live, "暖帧不新收费或替换作者影子owner");
                assert_eq!(
                    fixture::depth(&actual, &context, &format!("{label}-warm")),
                    depth
                );
                super::super::image::save(&format!("{label}-actual"), "rgba16f", &first.hdr);
                super::super::image::save(
                    &format!("{label}-geometry-oracle"),
                    "rgba16f",
                    &expected.hdr,
                );
                super::super::image::save(&label, "json", &serde_json::to_vec_pretty(&serde_json::json!({
                    "attributes":attributes,"wind":wind,"mask":mask,"independent_geometry_left":crop,
                    "hidden_caster":true,"point_faces":6,"spot_faces":1,
                    "full_depth_bitwise_equal":true,"hdr_bitwise_equal":true,
                    "shadow_slots":shadow_slots,"live_author_pipelines":live,
                    "warm_created_pipelines":actual.diagnostics().scene_programs.frame_created_pipelines,
                    "diagnostics":actual.diagnostics(),
                })).unwrap());
                f::settle(&mut actual, &context);
                drop(actual);
                assert_eq!(counter.live(), 0, "最后真实帧读者结束必须退还影子票据");
            }
        }
    }
}
