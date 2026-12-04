//! 四个真实提交帧持续比较未改的TAA输入；Post结果不得反馈放大历史。
use super::*;
pub(super) fn run(context: &Arc<xor_gpu::GpuContext>, p: &project::Project) {
    for taa in [TemporalAaMode::Disabled, TemporalAaMode::Taa] {
        let tag = if taa == TemporalAaMode::Taa {
            "taa"
        } else {
            "bloom"
        };
        let mut base =
            fixture::renderer(context, p, SceneMsaaMode::Disabled, taa, true, false, false);
        let mut actual =
            fixture::renderer(context, p, SceneMsaaMode::Disabled, taa, true, true, false);
        let mut facts = Vec::new();
        for index in 0..if taa == TemporalAaMode::Taa { 4 } else { 1 } {
            let before = capture::run(
                &mut base,
                context,
                p,
                &format!("{tag}-base-{index}"),
                false,
                0,
            );
            let after = capture::run(
                &mut actual,
                context,
                p,
                &format!("{tag}-post-{index}"),
                false,
                0,
            );
            facts.push(oracle::depth_scale(&before, &after));
            assert!(actual
                .diagnostics()
                .passes
                .contains(&ProductionPass::BloomExtract));
            assert!(actual
                .diagnostics()
                .passes
                .contains(&ProductionPass::Tonemap));
            if taa == TemporalAaMode::Taa {
                assert!(actual
                    .diagnostics()
                    .passes
                    .contains(&ProductionPass::TemporalAa));
            }
            // TAA关闭时，独立改几何发光与背景的参考沿原Bloom/Tone产生整幅SDR oracle。
            if taa == TemporalAaMode::Disabled {
                let mut reference =
                    fixture::renderer(context, p, SceneMsaaMode::Disabled, taa, true, false, false);
                let (mut scene, _) = fixture::scene(p, false, false);
                for o in &mut scene.objects {
                    o.material.inline_surface.emissive_strength *=
                        if o.position[2] > -2.05 { 2.0 } else { 0.5 };
                }
                reference.set_scene(&scene);
                let mut requests = fixture::requests(&reference, false);
                for v in &mut requests {
                    for c in &mut v.clear_color[..3] {
                        *c *= 0.5;
                    }
                }
                let expected = capture::encode(&mut reference, context, &requests, 0)
                    .unwrap()
                    .submit(context, p, "bloom-independent-inline");
                oracle::equal_sdr(&expected, &after);
            }
        }
        p.record(&format!("{tag}-temporal"),json!({"language":p.language,"same_frame_exact_values":facts,"continuous_submitted_frames":facts.len(),"history_not_post_feedback":taa==TemporalAaMode::Taa,"bloom_and_tone_actual":true,"normal_product_acceptance":false}));
    }
}
