//! 两真实family的独立Compute与生产direct/Attributes输出严格比较，重排与零mask收口。
use super::{fixture as f, *};
#[test]
#[ignore = "真实GPU：独立Shadow caster Count/Scan/Scatter/Args、两族分页与直接/属性降级等价"]
fn shadow_casters_independent_gpu_families_match_direct_and_attributes() {
    let (scene, assets) = f::input();
    let views = f::views(&scene);
    for attributes in [false, true] {
        let ctx = f::context(attributes);
        let mut actual = f::renderer(&ctx, &scene, &assets, f::config(true, true));
        let mut reference = f::renderer(&ctx, &scene, &assets, f::config(false, false));
        assert!(
            actual.scene.shadow_casters.is_none(),
            "初始化默认不分配caster目录"
        );
        let a = f::draw(&mut actual, &ctx, &views);
        let b = f::draw(&mut reference, &ctx, &views);
        let label = format!("e57-selection-attributes{attributes}");
        f::equal(&label, &a, &b);
        f::save(&format!("{label}-recorded"), &actual, &a);
        observation::mask_binding(&actual, &ctx, &label);
        assert!(
            !actual.scene.mesh.instance_objects.iter().any(|id| matches!(
                id.as_deref(),
                Some("render-disabled" | "hidden-default-absent")
            )),
            "不可渲染/默认隐藏不能被投影政策复活"
        );
        assert!(
            actual.scene.geometry_pages.memory().page_count >= 2,
            "必须实际分页"
        );
        assert!(
            actual
                .scene
                .mesh
                .base_fragments
                .iter()
                .any(|range| range.end - range.start > 1),
            "必须actual physical alias fanout"
        );
        let depths: Vec<_> = (0..2)
            .map(|slot| {
                let a = observation::depth(
                    &actual,
                    &ctx,
                    slot,
                    &format!("{label}-family{slot}-actual"),
                    true,
                );
                let b = observation::depth(
                    &reference,
                    &ctx,
                    slot,
                    &format!("{label}-family{slot}-direct"),
                    true,
                );
                assert_eq!(a, b, "真实Mask/Opaque独立间接不得改变Shadow");
                a
            })
            .collect();
        assert_ne!(
            depths[0], depths[1],
            "camera-visible object层资格应让族内容不同"
        );
        if attributes {
            assert!(actual.scene.shadow_casters.is_none());
        } else {
            assert!(
                actual.scene.visibility.is_none(),
                "启用LOD后camera visibility None不能禁用独立caster"
            );
            observation::caster(&actual, &ctx, &scene, &views, &label);
        }
        let mut reversed = views.clone();
        reversed.reverse();
        let a = f::draw(&mut actual, &ctx, &reversed);
        let b = f::draw(&mut reference, &ctx, &reversed);
        f::equal(&format!("{label}-reorder"), &a, &b);
        for slot in 0..2 {
            assert_eq!(
                observation::depth(
                    &actual,
                    &ctx,
                    slot,
                    &format!("{label}-reorder-family{slot}"),
                    true
                ),
                depths[1 - slot]
            );
        }
        if !attributes {
            observation::caster(
                &actual,
                &ctx,
                &scene,
                &reversed,
                &format!("{label}-reorder"),
            );
        }
        let mut zero = scene.clone();
        zero.lights[0].shadow_caster_mask = CanvasLayerMask::NONE;
        actual.set_scene(&zero);
        let mut zero_views = views.clone();
        for view in &mut zero_views {
            view.view_camera.as_mut().unwrap().camera.cull_mask = CanvasLayerMask::NONE;
        }
        let capture = f::draw(&mut actual, &ctx, &zero_views);
        f::save(&format!("{label}-zero"), &actual, &capture);
        for slot in 0..2 {
            assert!(observation::depth(
                &actual,
                &ctx,
                slot,
                &format!("{label}-zero-family{slot}"),
                false
            )
            .iter()
            .all(|&b| b == 1.0f32.to_bits()));
        }
        if let Some(caster) = &actual.scene.shadow_casters {
            let (args, _, _, _) = caster.test_outputs();
            assert!(f::words(&ctx, args, &format!("{label}-zero-args"))
                .as_chunks::<5>()
                .0
                .iter()
                .all(|row| row[1] == 0));
        }
    }
}
