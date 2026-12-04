//! 千灯实际FS对照独立f64局部衰减与BRDF方程；集中/分布Point/Spot分开验证。
use super::local_lighting_support::{capture, config, covered, fixture, half_rounding};
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};

fn reference(scene: &CanvasSceneSnapshot, pixel: usize) -> [f64; 3] {
    let world = [
        (pixel % 64) as f64 / 32.0 + 1.0 / 64.0 - 1.0,
        1.0 - (pixel / 64) as f64 / 32.0 - 1.0 / 64.0,
        0.0,
    ];
    let surface = &scene.objects[0].material.inline_surface;
    let mut result = core::array::from_fn(|axis| {
        f64::from(surface.base_color[axis]) * 0.035 * (1.0 - f64::from(surface.metallic))
    });
    for light in &scene.lights {
        let to_light =
            core::array::from_fn::<_, 3, _>(|axis| f64::from(light.position[axis]) - world[axis]);
        let distance = to_light
            .iter()
            .map(|value| value * value)
            .sum::<f64>()
            .sqrt()
            .max(0.0001);
        let direction = to_light.map(|value| value / distance);
        let falloff = (1.0 - distance / f64::from(light.range.max(0.01)))
            .clamp(0.0, 1.0)
            .powi(2)
            / (1.0 + distance * distance * 0.15);
        let mut cone = 1.0;
        if light.kind == CanvasLightKind::Spot {
            let spot = super::tangent_probe::unit(light.direction.map(f64::from));
            let alignment = spot
                .into_iter()
                .zip(direction)
                .map(|(a, b)| -a * b)
                .sum::<f64>();
            let lower = light
                .spot_outer_angle_degrees
                .clamp(1.0, 89.0)
                .to_radians()
                .cos();
            let upper = (lower + 0.08).min(1.0);
            let blend = ((alignment - f64::from(lower)) / f64::from(upper - lower)).clamp(0.0, 1.0);
            cone = blend * blend * (3.0 - 2.0 * blend);
        }
        let energy = f64::from((light.intensity / 1000.0).clamp(0.0, 16.0));
        let case = super::brdf_numerics::Case {
            normal: [0.0, 0.0, 1.0, surface.roughness],
            view: [0.0, 0.0, 1.0, surface.metallic],
            light: [
                direction[0] as f32,
                direction[1] as f32,
                direction[2] as f32,
                0.0,
            ],
            base: surface.base_color,
            radiance: core::array::from_fn(|axis| {
                if axis < 3 {
                    (f64::from(light.color[axis].max(0.0)) * energy * falloff * cone) as f32
                } else {
                    0.0
                }
            }),
        };
        let evaluated = super::brdf_reference::reference(&case);
        for axis in 0..3 {
            result[axis] += evaluated[4 + axis];
        }
    }
    result.map(|value| value / 64.0)
}

fn verify(scene: &CanvasSceneSnapshot, capture: &super::hdr_probe::Capture, label: &str) {
    let mut tested = 0;
    let mut worst = 0.0_f64;
    for pixel in (0..64 * 64).step_by(23) {
        if !covered(&capture.depth, pixel) {
            continue;
        }
        let actual = super::hdr_probe::pixel(&capture.hdr, pixel);
        let expected = reference(scene, pixel);
        for axis in 0..3 {
            // 1024次f32累加误差上界与最终16F量化分别预算，范围不覆盖缺整组灯。
            let accumulation = 4.0
                * scene.lights.len() as f64
                * f64::from(f32::EPSILON)
                * expected[axis].abs().max(1e-5);
            let tolerance = half_rounding(&capture.hdr, pixel, axis) + accumulation;
            let error = (actual[axis] - expected[axis]).abs();
            worst = worst.max(error);
            assert!(
                error <= tolerance,
                "{label} pixel={pixel} axis={axis} actual={} reference={} error={error} tolerance={tolerance}",
                actual[axis],
                expected[axis]
            );
        }
        tested += 1;
    }
    assert!(tested > 30, "必须回读真实三角区域");
    eprintln!(
        "Local lights {label} count={} pixels={tested} absolute_error={worst}",
        scene.lights.len()
    );
}

#[test]
#[ignore = "真实GPU：1024集中Point/Spot和分布混合灯逐像素对照独立f64衰减/BRDF"]
fn thousand_concentrated_and_distributed_lights_match_independent_reference() {
    let (device, queue) = device(false);
    let config = config();
    let (mut scene, assets) = fixture(0);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_assets(&assets);
    for (label, concentrated, kind) in [
        ("1024-point-concentrated", true, CanvasLightKind::Point),
        ("1024-spot-concentrated", true, CanvasLightKind::Spot),
        ("1024-mixed-distributed", false, CanvasLightKind::Point),
    ] {
        scene.lights = (0..1024)
            .map(|index| {
                let mut light = CanvasSceneLight::new(format!("scale-{index}"), kind);
                light.direction = [0.0, 0.0, -1.0];
                light.spot_outer_angle_degrees = 48.0;
                light.color = [0.6, 0.4, 0.2];
                light.intensity = 0.8;
                light.position = [0.0, 0.0, 1.2];
                light.range = 5.0;
                if !concentrated {
                    light.kind = if index % 2 == 0 {
                        CanvasLightKind::Point
                    } else {
                        CanvasLightKind::Spot
                    };
                    light.position = [
                        (index % 32) as f32 * 0.25 - 3.875,
                        (index / 32) as f32 * 0.25 - 3.875,
                        0.35 + (index % 5) as f32 * 0.1,
                    ];
                    light.range = 0.7 + (index % 7) as f32 * 0.08;
                    light.intensity = 12.0;
                }
                light
            })
            .collect();
        renderer.set_scene(&scene);
        let image = capture(&mut renderer, &device, &queue, config, label);
        let lighting = renderer.diagnostics().local_lighting;
        assert!(lighting.forward_plus && lighting.compute_dispatches > 0);
        assert_eq!(lighting.source_local_lights, 1024);
        assert!(lighting.tile_mask_capacity_bytes > 0);
        assert!(lighting.light_table_capacity_bytes >= 1024 * 64);
        verify(&scene, &image, label);
        render_frame(&mut renderer, &device, &queue);
        assert_eq!(
            renderer.diagnostics().local_lighting.uploaded_light_bytes,
            0
        );
    }
}
