//! 第五盏真实光照、Uniform→Compute/Storage 线性叠加以及稳定/单灯增量上传。
use super::local_lighting_support::{capture, config, covered, fixture, half_rounding};
use super::*;

#[test]
#[ignore = "真实GPU：第五盏实际改变HDR，六灯与单灯减环境的独立半浮点线性参考一致"]
fn forward_plus_fifth_light_and_six_light_hdr_sum_are_real() {
    let (device, queue) = device(false);
    let config = config();
    let (mut scene, assets) = fixture(6);
    let all_lights = scene.lights.clone();
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_assets(&assets);
    scene.lights.truncate(4);
    renderer.set_scene(&scene);
    let four = capture(&mut renderer, &device, &queue, config, "local-four-uniform");
    assert!(!renderer.diagnostics().local_lighting.forward_plus);
    scene.lights.push(all_lights[4].clone());
    renderer.set_scene(&scene);
    let five = capture(
        &mut renderer,
        &device,
        &queue,
        config,
        "local-five-forward-plus",
    );
    assert!(renderer.diagnostics().local_lighting.forward_plus);
    assert_eq!(renderer.diagnostics().local_lighting.source_local_lights, 5);
    assert!(renderer.diagnostics().local_lighting.compute_dispatches > 0);
    assert_ne!(four.hdr, five.hdr, "第五盏不能继续被截断");
    let center = 32 * 64 + 32;
    assert!(covered(&five.depth, center));
    let four_center = super::hdr_probe::pixel(&four.hdr, center);
    let five_center = super::hdr_probe::pixel(&five.hdr, center);
    assert!(five_center[..3]
        .iter()
        .zip(four_center)
        .all(|(five, four)| *five > four));
    scene.lights = all_lights.clone();
    renderer.set_scene(&scene);
    let six = capture(
        &mut renderer,
        &device,
        &queue,
        config,
        "local-six-forward-plus",
    );

    let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    reference.set_assets(&assets);
    scene.lights.clear();
    reference.set_scene(&scene);
    let ambient = capture(
        &mut reference,
        &device,
        &queue,
        config,
        "local-zero-ambient",
    );
    let singles = all_lights
        .into_iter()
        .enumerate()
        .map(|(index, light)| {
            scene.lights = vec![light];
            reference.set_scene(&scene);
            let image = capture(
                &mut reference,
                &device,
                &queue,
                config,
                &format!("local-single-{index}-uniform"),
            );
            assert!(!reference.diagnostics().local_lighting.forward_plus);
            image
        })
        .collect::<Vec<_>>();
    let mut tested = 0;
    let mut worst = 0.0_f64;
    for pixel in 0..64 * 64 {
        if !covered(&six.depth, pixel) {
            continue;
        }
        let actual = super::hdr_probe::pixel(&six.hdr, pixel);
        let base = super::hdr_probe::pixel(&ambient.hdr, pixel);
        for axis in 0..3 {
            let expected = base[axis]
                + singles
                    .iter()
                    .map(|single| super::hdr_probe::pixel(&single.hdr, pixel)[axis] - base[axis])
                    .sum::<f64>();
            // 每张16F均有一次独立量化；加法参考显式累加这些误差上界。
            let quantization = half_rounding(&six.hdr, pixel, axis)
                + (singles.len() - 1) as f64 * half_rounding(&ambient.hdr, pixel, axis)
                + singles
                    .iter()
                    .map(|single| half_rounding(&single.hdr, pixel, axis))
                    .sum::<f64>();
            let arithmetic = 32.0 * f64::from(f32::EPSILON) * expected.abs().max(1e-5);
            let error = (actual[axis] - expected).abs();
            worst = worst.max(error);
            assert!(
                error <= quantization + arithmetic,
                "pixel={pixel} axis={axis} actual={} sum={expected} error={error} quant={quantization}",
                actual[axis]
            );
        }
        tested += 1;
    }
    assert!(tested > 500, "必须检验实际三角覆盖");
    eprintln!("Local lights six-versus-independent-uniform pixels={tested} max={worst}");
}

#[test]
#[ignore = "真实GPU：稳定多灯上传0B，改变一个灯64B且实例/几何/材质0B"]
fn forward_plus_stable_and_single_light_edits_keep_sparse_uploads() {
    let (device, queue) = device(false);
    let config = config();
    let (mut scene, assets) = fixture(6);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let initial = capture(
        &mut renderer,
        &device,
        &queue,
        config,
        "local-upload-initial",
    );
    assert!(
        renderer
            .diagnostics()
            .local_lighting
            .light_table_capacity_bytes
            >= 6 * 64
    );
    let geometry = renderer.scene.mesh.vertices.as_ptr();
    let stable = capture(
        &mut renderer,
        &device,
        &queue,
        config,
        "local-upload-stable",
    );
    assert_eq!(initial.hdr, stable.hdr);
    assert_eq!(
        renderer.diagnostics().local_lighting.uploaded_light_bytes,
        0
    );
    assert_eq!(renderer.diagnostics().local_lighting.bind_groups_created, 0);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
    scene.lights[4].intensity *= 1.5;
    renderer.set_scene(&scene);
    let changed = capture(
        &mut renderer,
        &device,
        &queue,
        config,
        "local-upload-one-edit",
    );
    let diagnostics = renderer.diagnostics();
    assert_eq!(diagnostics.local_lighting.uploaded_light_bytes, 64);
    assert_eq!(diagnostics.uploaded_vertex_bytes, 0);
    assert_eq!(diagnostics.uploaded_index_bytes, 0);
    assert_eq!(diagnostics.uploaded_instance_bytes, 0);
    assert_eq!(diagnostics.uploaded_material_parameter_bytes, 0);
    assert_eq!(renderer.scene.mesh.vertices.as_ptr(), geometry);
    assert_ne!(initial.hdr, changed.hdr, "单灯补丁必须被FS消费");
    let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    reference.set_assets(&assets);
    reference.set_scene(&scene);
    let full = capture(
        &mut reference,
        &device,
        &queue,
        config,
        "local-upload-full-reference",
    );
    assert_eq!(changed.hdr, full.hdr);
}
