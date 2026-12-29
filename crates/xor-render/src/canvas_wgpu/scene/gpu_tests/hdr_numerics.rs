//! 真正16F附件/完整后处理的独立峰值与色调映射参考。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
use crate::production::{RenderAssetSnapshot, TonemapOperator};

pub(super) fn fixture() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::tangent_probe::fixture([1.0; 3], false, false, 1.0);
    let object = &mut scene.objects[0];
    object.material.inline_surface.base_color = [1.0; 4];
    object.material.inline_surface.metallic = 1.0;
    object.material.inline_surface.roughness = 0.04;
    assets.meshes[0].vertices = assets.meshes[0]
        .vertices
        .iter()
        .map(|vertex| {
            let mut vertex = *vertex;
            vertex.normal = [0.0, 0.0, 1.0];
            vertex.tangent = [1.0, 0.0, 0.0, 1.0];
            vertex
        })
        .collect::<Vec<_>>()
        .into();
    let mut light = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    light.direction = [0.0, 0.0, -1.0];
    light.intensity = 80_000.0;
    scene.lights = vec![light];
    (scene, assets)
}
fn srgb(linear: f64) -> u8 {
    let value = if linear <= 0.0031308 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
fn mapped(value: f64, operator: TonemapOperator) -> u8 {
    let linear = match operator {
        TonemapOperator::Aces => ((value * (2.51 * value + 0.03))
            / (value * (2.43 * value + 0.59) + 0.14))
            .clamp(0.0, 1.0),
        TonemapOperator::Reinhard => value / (1.0 + value),
        TonemapOperator::Linear => value.clamp(0.0, 1.0),
        // 该峰值夹具三通道等亮，因此只剩黑位与肩部的标量响应。
        TonemapOperator::PbrNeutral => {
            let grey = if value < 0.08 {
                6.25 * value * value
            } else {
                value - 0.04
            };
            if grey <= 0.76 {
                grey
            } else {
                1.0 - 0.0576 / (grey - 0.52)
            }
        }
    };
    srgb(linear)
}

#[test]
#[ignore = "真实GPU：低粗糙度高光写16F、Bloom单位和EV±12/ACES/Reinhard独立参考"]
fn production_hdr_peak_and_post_units_match_independent_reference() {
    let (device, queue) = device(false);
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Disabled,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    let (scene, assets) = fixture();
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    let reference = 8.0 / (4.0 * std::f64::consts::PI * f64::from(0.04_f32).powi(4)) / 64.0;
    let center = 32 * 64 + 32;
    for operator in [
        TonemapOperator::Aces,
        TonemapOperator::Reinhard,
        TonemapOperator::Linear,
        TonemapOperator::PbrNeutral,
    ] {
        for bloom in [false, true] {
            for ev in [-12.0_f32, 0.0, 12.0] {
                let mut config = config;
                config.tonemap = operator;
                config.exposure_ev = ev;
                config.bloom.enabled = bloom;
                let capture = super::hdr_probe::capture(&renderer, &device, &queue, config);
                let name = format!("hdr-{operator:?}-bloom{bloom}-ev{ev}");
                super::image::save(&name, "rgba16f", &capture.hdr);
                super::image::save(&(name.clone() + "-bloom"), "rgba16f", &capture.bloom);
                super::image::save(&name, "rgba", &capture.final_image);
                for bytes in [&capture.hdr, &capture.bloom] {
                    for component in bytes.as_chunks::<2>().0 {
                        let value = super::hdr_probe::half(u16::from_le_bytes(*component));
                        assert!(value.is_finite() && value >= 0.0, "{name}: {value}");
                    }
                }
                let hdr = super::hdr_probe::pixel(&capture.hdr, center);
                let glow = super::hdr_probe::pixel(&capture.bloom, center);
                for axis in 0..3 {
                    assert!(
                        (hdr[axis] - reference).abs() / reference < 0.001,
                        "{name} hdr={} reference={reference}",
                        hdr[axis]
                    );
                    if bloom {
                        let extraction = hdr[axis] - f64::from(config.bloom.threshold) / 64.0
                            + f64::from(config.bloom.knee) / 64.0;
                        assert!(
                            (glow[axis] - extraction).abs() / extraction < 0.002,
                            "Bloom阈值必须采用相同HDR单位: {name}"
                        );
                    }
                    let value = (hdr[axis]
                        + glow[axis]
                            * if bloom {
                                f64::from(config.bloom.intensity)
                            } else {
                                0.0
                            })
                        * 64.0
                        * 2.0_f64.powf(f64::from(ev));
                    let expected = mapped(value, operator);
                    assert!(
                        capture.final_image[center * 4 + axis].abs_diff(expected) <= 1,
                        "色调映射必须还原HDR单位: {name}"
                    );
                }
                assert_eq!(capture.final_image[center * 4 + 3], 255);
                eprintln!(
                    "HDR {name} reference={reference} actual={} bloom={} output={:?}",
                    hdr[0],
                    glow[0],
                    &capture.final_image[center * 4..center * 4 + 4]
                );
            }
        }
    }
    assert_eq!(renderer.diagnostics().capabilities.hdr_encoding_version, 2);
    assert_eq!(
        renderer
            .diagnostics()
            .capabilities
            .scene_uniform_abi_version,
        super::super::parameters::SCENE_PARAMS_ABI_VERSION
    );
}

#[test]
#[ignore = "真实GPU：普通亮度unlit、HDR量化、Bloom阈值与最终sRGB独立方程"]
fn production_unlit_and_bloom_threshold_preserve_linear_brightness() {
    let (device, queue) = device(false);
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Disabled,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    let (mut scene, assets) = fixture();
    scene.objects[0].material.inline_surface.unlit = true;
    scene.objects[0].material.inline_surface.base_color = [1.5, 0.75, 0.375, 1.0];
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    let center = 32 * 64 + 32;
    for bloom in [false, true] {
        let mut config = config;
        config.bloom.enabled = bloom;
        let capture = super::hdr_probe::capture(&renderer, &device, &queue, config);
        let name = format!("hdr-unlit-bloom{bloom}");
        super::image::save(&name, "rgba16f", &capture.hdr);
        super::image::save(&(name.clone() + "-bloom"), "rgba16f", &capture.bloom);
        super::image::save(&name, "rgba", &capture.final_image);
        let hdr = super::hdr_probe::pixel(&capture.hdr, center);
        let glow = super::hdr_probe::pixel(&capture.bloom, center);
        for (axis, expected) in [1.5, 0.75, 0.375].into_iter().enumerate() {
            assert!((hdr[axis] * 64.0 - expected).abs() < 0.001);
            let expected_glow = if bloom {
                expected * (1.5 - 1.0 + 0.5) / 1.5
            } else {
                0.0
            };
            assert!(
                (glow[axis] * 64.0 - expected_glow).abs() < 0.002,
                "普通亮度Bloom必须与阈值/knee同单位: {name} {} {expected_glow}",
                glow[axis] * 64.0
            );
            let expected_pixel = mapped(
                expected + expected_glow * f64::from(config.bloom.intensity),
                config.tonemap,
            );
            assert!(capture.final_image[center * 4 + axis].abs_diff(expected_pixel) <= 1);
        }
        eprintln!(
            "HDR {name} linear={:?} bloom={:?} output={:?}",
            hdr.map(|v| v * 64.0),
            glow.map(|v| v * 64.0),
            &capture.final_image[center * 4..center * 4 + 4]
        );
    }
}
