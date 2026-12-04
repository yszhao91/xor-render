//! 公开Canvas入口的排序透明：独立线性HDR over公式、depth及直接/间接一致性。
use super::*;
use crate::{
    canvas_scene::{CanvasGizmoMode, EnvironmentMode},
    production::RenderAlphaMode,
};

fn fixture() -> (CanvasSceneSnapshot, crate::production::RenderAssetSnapshot) {
    let (mut scene, assets) = super::hdr_numerics::fixture();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.lights.clear();
    let prototype = scene.objects[0].clone();
    // 故意以近、背景、远的来源次序建立；不能按batch出现次序绘制透明。
    scene.objects = [
        ("near", 0.2, [1.0, 0.0, 0.0, 0.5], RenderAlphaMode::Blend),
        (
            "background",
            -0.2,
            [0.0, 0.0, 1.0, 1.0],
            RenderAlphaMode::Opaque,
        ),
        ("far", 0.0, [0.0, 1.0, 0.0, 0.5], RenderAlphaMode::Blend),
    ]
    .into_iter()
    .map(|(id, z, color, mode)| {
        let mut object = prototype.clone();
        object.id = id.into();
        object.position = [0.0, 0.0, z];
        let surface = &mut object.material.inline_surface;
        surface.alpha_mode = mode;
        surface.unlit = true;
        surface.base_color = color;
        surface.emissive_color = [0.0; 3];
        object
    })
    .collect();
    (scene, assets)
}

#[test]
#[ignore = "真实GPU：BLEND按实例排序，线性HDR over、无透明深度写、共享几何/间接不透明一致"]
fn production_sorted_blend_matches_independent_hdr_and_preserves_opaque_depth() {
    let (device, queue) = device(false);
    let (scene, assets) = fixture();
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut images = Vec::new();
    for visibility in [false, true] {
        let mut renderer = WgpuCanvasRenderer::with_config(
            &device,
            FORMAT,
            1,
            ProductionRendererConfig {
                gpu_visibility: visibility,
                ..config
            },
        );
        renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        render_frame(&mut renderer, &device, &queue);
        assert_eq!(renderer.scene.mesh.transparent.len(), 2);
        let actual = super::hdr_probe::capture(&renderer, &device, &queue, config);
        let index = 32 * 64 + 32;
        let color = super::hdr_probe::pixel(&actual.hdr, index);
        for (axis, expected) in [0.5 / 64.0, 0.25 / 64.0, 0.25 / 64.0]
            .into_iter()
            .enumerate()
        {
            assert!(
                (color[axis] - expected).abs() <= 1.0e-6,
                "HDR over {color:?}"
            );
        }
        let mut opaque = scene.clone();
        opaque.objects.retain(|object| object.id == "background");
        renderer.set_scene(&opaque);
        render_frame(&mut renderer, &device, &queue);
        let reference = super::hdr_probe::capture(&renderer, &device, &queue, config);
        assert_eq!(actual.depth, reference.depth, "透明不得写深度");
        assert_ne!(actual.hdr, reference.hdr, "须有实际透明覆盖");
        super::image::save(
            &format!("blend-visible-{visibility}"),
            "rgba16f",
            &actual.hdr,
        );
        super::image::save(
            &format!("blend-visible-{visibility}"),
            "rgba",
            &actual.final_image,
        );
        images.push(actual.final_image);
        let mut only_blend = scene.clone();
        only_blend
            .objects
            .retain(|object| object.id != "background");
        renderer.set_scene(&only_blend);
        render_frame(&mut renderer, &device, &queue);
        assert_eq!(
            renderer.diagnostics().work.compute_dispatches,
            0,
            "纯透明无边线消费者时不运行无人消费的Opaque可见性"
        );
    }
    assert_eq!(images[0], images[1]);
}
