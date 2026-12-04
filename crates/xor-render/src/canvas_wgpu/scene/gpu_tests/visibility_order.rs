//! 不同材质的重叠表面是顺序合同，而不只是可见对象集合相同。
use super::*;

#[test]
#[ignore = "真实 GPU：跨扫描块的重叠表面、多材质参数、零可见和再次入视保持顺序"]
fn ordered_compaction_preserves_coplanar_material_coverage_across_blocks() {
    let (device, queue) = device(false);
    let mut snapshot = CanvasSceneSnapshot {
        objects: (0..257)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("layer-{i}"), CanvasSceneShape::Cube);
                object.cast_shadows = false;
                object.material.inline_surface.unlit = true;
                object.material.inline_surface.base_color = [
                    (i % 3) as f32 * 0.4,
                    (i % 5) as f32 * 0.2,
                    (i % 7) as f32 * 0.15,
                    1.0,
                ];
                if i % 5 == 0 {
                    object.position[0] = 10000.0;
                }
                object
            })
            .collect(),
        ..Default::default()
    };
    let mut gpu = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut direct = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_visibility: false,
            ..Default::default()
        },
    );
    gpu.set_display_style(CanvasDisplayStyle::Shaded);
    direct.set_display_style(CanvasDisplayStyle::Shaded);
    for iteration in 0..6 {
        if iteration == 2 {
            for object in &mut snapshot.objects {
                object.position[0] = 10000.0;
            }
        }
        if iteration == 4 {
            for object in &mut snapshot.objects {
                object.position[0] = 0.0;
            }
        }
        gpu.set_scene(&snapshot);
        direct.set_scene(&snapshot);
        let actual =
            super::image::pixels(&render_frame(&mut gpu, &device, &queue), &device, &queue);
        let expected =
            super::image::pixels(&render_frame(&mut direct, &device, &queue), &device, &queue);
        assert_eq!(
            actual, expected,
            "重叠材质覆盖顺序错误：iteration={iteration}"
        );
        let (args, _, bins, _) = gpu.scene.visibility.as_ref().unwrap().test_outputs();
        assert_eq!(bins, 1);
        let count = super::visibility::read_buffer(&device, &queue, args, 0, 20)[1];
        assert_eq!(
            count,
            if (2..4).contains(&iteration) {
                0
            } else if iteration < 2 {
                205
            } else {
                257
            }
        );
        assert_eq!(gpu.diagnostics().work.indirect_indexed_draw_calls, 1);
    }
}
