//! 表面/间接/透明/Mask/线框都必须使用匹配采样的真实主图PSO。
use super::{fixture::*, *};
use crate::production::RenderAlphaMode;

fn mixed() -> (CanvasSceneSnapshot, crate::production::RenderAssetSnapshot) {
    let (mut scene, assets) = triangle();
    let prototype = scene.objects[0].clone();
    scene.objects = [
        ("near", 0.2, [1.0, 0.0, 0.0, 0.5], RenderAlphaMode::Blend),
        (
            "background",
            -0.2,
            [0.0, 0.0, 1.0, 1.0],
            RenderAlphaMode::Opaque,
        ),
        ("far", 0.0, [0.0, 1.0, 0.0, 0.5], RenderAlphaMode::Blend),
        (
            "discarded-mask",
            0.4,
            [1.0, 1.0, 0.0, 0.2],
            RenderAlphaMode::Mask,
        ),
    ]
    .into_iter()
    .map(|(id, z, color, mode)| {
        let mut object = prototype.clone();
        object.id = id.into();
        object.position = [0.0, 0.0, z];
        let surface = &mut object.material.inline_surface;
        surface.base_color = color;
        surface.alpha_mode = mode;
        surface.alpha_cutoff = 0.5;
        object
    })
    .collect();
    (scene, assets)
}

#[test]
#[ignore = "真实GPU：4×主图direct/visible surface、Mask、排序Blend和普通/高亮edge PSO一致"]
fn msaa4x_direct_indirect_mask_sorted_blend_and_edge_pipelines_match() {
    let context = context();
    let (scene, assets) = mixed();
    let request = request(
        "MSAA混合表面",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Scene3D,
    );
    let config = config(SceneMsaaMode::Msaa4x, u64::MAX);
    let mut direct = renderer(&context, config, 1);
    let mut indirect = renderer(
        &context,
        ProductionRendererConfig {
            gpu_visibility: true,
            ..config
        },
        1,
    );
    for renderer in [&mut direct, &mut indirect] {
        renderer.set_scene(&scene);
        renderer.set_assets(&assets);
    }
    let plain = capture(&mut direct, &context, std::slice::from_ref(&request));
    let visible = capture(&mut indirect, &context, std::slice::from_ref(&request));
    assert_eq!(plain.hdr, visible.hdr);
    assert_eq!(plain.output, visible.output);
    assert!(indirect.diagnostics().work.indirect_indexed_draw_calls > 0);
    let center = super::super::hdr_probe::pixel(&plain.hdr, 32 * 64 + 32);
    for (axis, expected) in [0.5 / 64.0, 0.25 / 64.0, 0.25 / 64.0]
        .into_iter()
        .enumerate()
    {
        assert!(
            (center[axis] - expected).abs() < 1.0e-6,
            "4×透明仍须独立线性over {center:?}"
        );
    }
    save("msaa4x-sorted-blend", &direct, &context, &plain);
    let mut without_mask = scene.clone();
    without_mask
        .objects
        .retain(|object| object.id != "discarded-mask");
    direct.set_scene(&without_mask);
    let cleared = capture(&mut direct, &context, std::slice::from_ref(&request));
    assert_eq!(
        plain.hdr, cleared.hdr,
        "Mask仍为discard，不能无契约改成A2C或污染深度"
    );

    direct.set_scene(&scene);
    for style in [CanvasDisplayStyle::ShadedEdges, CanvasDisplayStyle::Shaded] {
        let mut selected = scene.clone();
        for object in &mut selected.objects {
            object.selected = style == CanvasDisplayStyle::Shaded;
        }
        for renderer in [&mut direct, &mut indirect] {
            renderer.set_scene(&selected);
            renderer.set_display_style(style);
        }
        let plain = capture(&mut direct, &context, std::slice::from_ref(&request));
        let visible = capture(&mut indirect, &context, std::slice::from_ref(&request));
        assert_eq!(
            plain.hdr, visible.hdr,
            "4×普通/高亮边线direct/visible {style:?}"
        );
        assert_eq!(plain.output, visible.output);
        assert!(direct.diagnostics().work.submitted_lines > 0);
        save(
            &format!("msaa4x-raster-{style:?}"),
            &indirect,
            &context,
            &visible,
        );
    }
}
