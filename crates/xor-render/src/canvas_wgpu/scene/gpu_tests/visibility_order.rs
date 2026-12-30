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

#[test]
#[ignore = "真实 GPU：双投影分离区间重排、共面顺序与非整除尾部"]
fn ordered_indirect_bands_preserve_ids_and_color() {
    use super::cascaded_shadows::fixture as f;
    use crate::canvas_scene::CanvasLayerMask;
    let ctx = f::context(false);
    let (mut scene, assets) = f::scene();
    let requests = f::requests(&scene);
    for (n, layered) in [(256, true), (256, false), (255, true)] {
        scene.objects = (0..n)
            .map(|i| {
                let mut b = CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                b.layers = CanvasLayerMask::from_bits(3);
                b.position = [
                    0.,
                    0.,
                    if layered {
                        -12. + (i / 64) as f32 * 6.
                    } else {
                        0.
                    },
                ];
                b.cast_shadows = false;
                b.material.inline_surface.unlit = true;
                b.material.inline_surface.base_color = [(i % 5) as f32 / 5., 0.3, 0.5, 1.0];
                b
            })
            .collect();
        let mut config = super::data_layers::fixture::config();
        config.gpu_mesh_lod = false;
        let mut gpu = f::renderer(&ctx, &scene, &assets, config);
        config.gpu_visibility = false;
        config.gpu_multi_draw = false;
        let mut direct = f::renderer(&ctx, &scene, &assets, config);
        let actual = f::draw(&mut gpu, &ctx, &requests);
        let baseline = f::draw(&mut direct, &ctx, &requests);
        f::equal("组内重排保持 HDR 及输出", &actual, &baseline);
        let (_, visible, bins, count) = gpu.scene.visibility.as_ref().unwrap().test_outputs();
        assert_eq!((bins, count), (1, n));
        let indices = f::words(&ctx, visible, "band-indices");
        let expected: Vec<_> = (0..n)
            .map(|i| {
                if layered && n == 256 {
                    (3 - i / 64) * 64 + i % 64
                } else {
                    i
                }
            })
            .collect();
        for view in 0..2 {
            let begin = view * n as usize;
            assert_eq!(&indices[begin..begin + n as usize], expected.as_slice());
        }
    }
}
