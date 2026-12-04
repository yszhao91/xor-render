//! 只观察采样域：同实际BG读取维度、48B和固定层/Grad结果，不改变严格综合合同。
use super::{fixture as f, *};
mod probe;
mod schema;

#[test]
#[ignore = "真实GPU：E52单次采样域诊断，不预设固定层或Grad结果bitexact"]
fn texture_residency_sampling_domains_are_observed() {
    let context = f::context(false);
    let mut validations = Vec::new();
    for case in [0, 1] {
        let (mut scene, assets) = super::data::input(case);
        let mut config = f::config(MaterialTextureResidencyPolicy::MaxDimension(128));
        if case == 1 {
            scene.objects[0].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
            scene.objects[0].material.inline_surface.alpha_cutoff = 0.55;
            config.shadow_quality = ShadowQuality::Low;
        }
        let firsts = f::firsts(&assets, 128);
        let mut actual = f::renderer(&context, &scene, &assets, config);
        f::draw(&mut actual, &context);
        let (mut reference, views) = super::reference::full_view_reference(
            &context,
            &scene,
            &assets,
            config,
            firsts,
            &actual.scene.pipelines,
        );
        // 实际句柄观察与原allocation票据成对；保留至全部提交和回读结束。
        let a_owners = super::owners::Owners::new(&actual, &assets);
        let r_owners = super::owners::Owners::new(&reference, &assets);
        let probe = probe::Probe::new(&actual, &context);
        let label = format!("e52-sampling-domain-case{case}");
        let a_before = probe.read(&actual, &context, &format!("{label}-actual-before"));
        let r_before = probe.read(&reference, &context, &format!("{label}-fullview-before"));
        // 正常Clean绘制后再观察当前BG，避免只读旧BG而漏掉潜在prepare重绑。
        f::draw(&mut reference, &context);
        let a_after = probe.read(&actual, &context, &format!("{label}-actual-after"));
        let r_after = probe.read(&reference, &context, &format!("{label}-fullview-after"));
        let a_current = super::owners::Owners::new(&actual, &assets);
        let r_current = super::owners::Owners::new(&reference, &assets);
        let same = |old: &super::owners::Owners, new: &super::owners::Owners| {
            old.groups.len() == 1
                && new.groups.len() == 1
                && old.groups[0].0 == new.groups[0].0
                && old.sampling.len() == 1
                && new.sampling.len() == 1
                && old.sampling[0].0 == new.sampling[0].0
                && old.sampling[0].1.same_allocation(&new.sampling[0].1)
        };
        let a_same = same(&a_owners, &a_current);
        let r_same = same(&r_owners, &r_current);
        let expected = schema::expected_header(&assets, firsts);
        let identities = serde_json::json!({
            "actual_bg_and_sampling_owner_same":a_same,
            "reference_bg_and_sampling_owner_same":r_same,
            "actual_sampling_allocation":a_owners.sampling[0].1.id(),
            "reference_sampling_allocation":r_owners.sampling[0].1.id(),
            "reference_sampling_after":r_current.sampling[0].1.id(),
            "same_probe_pso_for_both_sides":true,
            "reference_clean_draw_was_executed":true,
        });
        // 所有raw/JSON先落盘；采样差异只是原始观测，不设置误差通过阈值。
        f::json(
            &label,
            schema::report(
                &a_before, &r_before, &a_after, &r_after, &expected, identities,
            ),
        );
        validations.push((
            a_before, r_before, a_after, r_after, expected, a_same, r_same,
        ));
        drop((views, a_owners, r_owners, a_current, r_current));
    }
    // 只对有精确作者合同的维度/48B和绑定寿命断言，fixed/Grad比较见JSON。
    for (a, r, aa, rr, expected, a_same, r_same) in validations {
        assert_eq!(&a[..schema::HEADER_WORDS], expected.as_slice());
        assert_eq!(&r[..schema::HEADER_WORDS], expected.as_slice());
        assert_eq!(&aa[..schema::HEADER_WORDS], expected.as_slice());
        assert_eq!(&rr[..schema::HEADER_WORDS], expected.as_slice());
        assert!(a_same && r_same, "诊断前后必须是原实际BG及48B owner");
    }
}
