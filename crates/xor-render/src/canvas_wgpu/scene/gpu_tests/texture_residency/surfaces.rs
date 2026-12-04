//! 五槽/两入口/三种形状及Mask Shadow；独立作者裁尾GPU参考逐字节验证。
use super::{fixture as f, *};

#[test]
#[ignore = "真实GPU：POT/NPOT/1xN各槽tail、独立48B/作者裁尾Full上传、Mask/Shadow"]
fn texture_residency_five_slots_and_mask_shadow_match_full_clamped_source() {
    for attributes in [false, true] {
        let context = f::context(attributes);
        for case in 0..3 {
            let (mut scene, assets) = super::data::input(case);
            if case == 0 {
                // 第二材质的base/emissive指向同一真POT分配；两BG共用同一全1的48B。
                let mut alias = scene.objects[0].clone();
                alias.id = "e52-shared-sampling-and-texture".into();
                alias.position = [0.4, 0.0, 0.0];
                alias.scale = [0.65; 3];
                alias.material.inline_surface.roughness = 0.4;
                alias.material.inline_textures.emissive =
                    alias.material.inline_textures.base_color.clone();
                scene.objects.push(alias);
            }
            let mut config = f::config(MaterialTextureResidencyPolicy::MaxDimension(128));
            if case == 1 {
                scene.objects[0].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
                scene.objects[0].material.inline_surface.alpha_cutoff = 0.55;
                config.shadow_quality = ShadowQuality::Low;
            }
            let firsts = f::firsts(&assets, 128);
            assert_eq!(firsts, [2, 1, 3, 0, 2], "独立作者目录各槽确实不同first");
            let mut actual = f::renderer(&context, &scene, &assets, config);
            let output = f::draw(&mut actual, &context);
            let label = format!("e52-surfaces-attrs{attributes}-case{case}");
            f::save(&label, &actual, &output);
            super::payload::verify(&actual, &context, &assets, firsts, &label);
            if case == 0 {
                let materials = actual.scene.materials.as_ref().unwrap();
                let groups = materials.test_bindings_with_resources();
                let mut counts = groups
                    .iter()
                    .map(|(_, leases)| leases.len())
                    .collect::<Vec<_>>();
                counts.sort_unstable();
                assert_eq!(
                    counts,
                    [6, 7],
                    "两BG分别4/5实际纹理owner，加参数/共享采样两票据"
                );
                assert_eq!(materials.test_sampling_owners().len(), 1);
                f::json(
                    &format!("{label}-alias"),
                    serde_json::json!({"actual_bg_dependency_counts":counts,
                    "actual_sampling_capacity":materials.sampling_capacity_bytes(),
                    "actual_dependencies":groups.iter().map(|(_, leases)| leases.iter().map(|lease| (lease.id(),lease.bytes())).collect::<Vec<_>>()).collect::<Vec<_>>() }),
                );
            }
            let (mut reference, views) = f::reference(
                &context,
                &scene,
                &assets,
                config,
                firsts,
                &actual.scene.pipelines,
            );
            let expected = f::draw(&mut reference, &context);
            f::equal(&label, &output, &expected);
            if !attributes && case == 1 {
                super::precision::observe(
                    &context,
                    &scene,
                    &assets,
                    config,
                    firsts,
                    &output,
                    &format!("{label}-precision"),
                );
            }
            if case == 1 {
                let a = super::super::geometry_paging::shadow_probe::read_with_coverage(
                    &actual,
                    &context,
                    &format!("{label}-actual-shadow"),
                    true,
                );
                let r = super::super::geometry_paging::shadow_probe::read_with_coverage(
                    &reference,
                    &context,
                    &format!("{label}-reference-shadow"),
                    true,
                );
                assert_eq!(
                    a, r,
                    "实际Mask Shadow必须与独立作者裁尾GPU参考覆盖逐字节一致"
                );
            }
            drop((views, reference));
        }
    }
}
