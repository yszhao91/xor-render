//! 同一设备对照实际专用与通用光栅路径。
use super::*;

#[test]
#[ignore = "真实 GPU：不透明直射管线与通用材质逐像素对照，逐帧改变视图和光照"]
fn isolated_sun_matches_general_when_lights_and_masks_change() {
    use crate::canvas_scene::{
        CanvasLayerMask, CanvasLightKind, CanvasSceneLight, EnvironmentMode,
    };
    let (device, queue) = device(false);
    let (mut scene, assets) = super::hdr_numerics::fixture();
    let make = |limit| {
        let mut r = WgpuCanvasRenderer::with_config(
            &device,
            FORMAT,
            1,
            ProductionRendererConfig {
                gpu_visibility: true,
                scene_optional_pipeline_limit: limit,
                ..config()
            },
        );
        r.set_assets(&assets);
        r
    };
    let mut actual = make(64);
    let mut reference = make(0);
    let mut first = None;
    for step in 0..11 {
        scene.environment.mode = if step == 1 {
            EnvironmentMode::Preview
        } else {
            EnvironmentMode::Disabled
        };
        scene.lights.truncate(1);
        if step == 2 {
            scene
                .lights
                .push(CanvasSceneLight::new("extra", CanvasLightKind::Point));
        }
        let object = &mut scene.objects[0];
        if step >= 7 {
            // 使用最高位验证完整层相交，不能先压缩层掩码再比较。
            object.lighting_layers = CanvasLayerMask::from_bits(1 << 31);
            scene.lights[0].illumination_mask =
                CanvasLayerMask::from_bits(if step == 7 { 1 } else { 1 << 31 });
        }
        object.scale[0] = if step == 3 { -0.8 } else { 1.0 };
        object.selected = step == 9;
        let m = &mut object.material.inline_surface;
        m.double_sided = step == 3;
        m.unlit = step == 4;
        m.alpha_mode = if step == 5 {
            RenderAlphaMode::Mask
        } else {
            RenderAlphaMode::Opaque
        };
        actual.set_scene(&scene);
        reference.set_scene(&scene);
        let a = capture(&mut actual, &device, &queue);
        let b = capture(&mut reference, &device, &queue);
        assert_eq!(
            a.iter().zip(&b).filter(|(x, y)| x != y).count(),
            0,
            "step={step}"
        );
        assert_eq!(
            actual.scene.view_uniforms.sun_only[0],
            !matches!(step, 1 | 2)
        );
        if matches!(step, 0 | 9 | 10) {
            assert_eq!(actual.scene.mesh.neutral_rgb(), step != 9);
        }
        if step == 0 {
            let batch = &actual.scene.mesh.batches[0];
            assert!(actual
                .scene
                .pipelines
                .sun_surface(true, actual.scene.mesh.neutral_rgb(), batch, 0)
                .is_some());
            assert!(reference
                .scene
                .pipelines
                .sun_surface(true, actual.scene.mesh.neutral_rgb(), batch, 0)
                .is_none());
            first = Some(a);
        } else if step == 5 {
            assert!(actual
                .scene
                .pipelines
                .sun_surface(
                    true,
                    actual.scene.mesh.neutral_rgb(),
                    &actual.scene.mesh.batches[0],
                    0
                )
                .is_none());
        } else if step == 7 {
            assert_ne!(first.as_ref(), Some(&a));
        } else if matches!(step, 6 | 8 | 10) {
            assert_eq!(first.as_ref(), Some(&a));
        }
    }
}
