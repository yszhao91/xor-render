//! 无高亮不提交隐藏线；可交换线消费同一可见段，Delta 混色保留覆盖顺序。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实 GPU：无高亮零边线、可交换边线间接图像、选择/悬停 Delta 转换及纯线框消费"]
fn visible_edges_and_highlight_delta_match_direct_images_without_hidden_work() {
    let (device, queue) = device(false);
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
    let scene = CanvasSceneSnapshot {
        objects: (0..257)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = if i % 3 == 0 {
                    [10000.0, 0.0, 0.0]
                } else {
                    [((i % 5) as f32 - 2.0) * 0.8, 0.0, 0.0]
                };
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    };
    gpu.set_scene(&scene);
    direct.set_scene(&scene);
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        gpu.set_display_style(style);
        direct.set_display_style(style);
        assert_eq!(
            image(&mut gpu, &device, &queue),
            image(&mut direct, &device, &queue)
        );
        assert_eq!(gpu.diagnostics().work.compute_dispatches, 4);
        let work = gpu.diagnostics().work;
        assert_eq!(
            work.indirect_indexed_draw_calls,
            if style == CanvasDisplayStyle::ShadedEdges {
                2
            } else {
                1
            }
        );
        assert_eq!(work.submitted_lines, 0, "间接线数未知，不能用候选填报");
        if style == CanvasDisplayStyle::Shaded {
            assert_eq!(
                direct.diagnostics().work.submitted_lines,
                0,
                "没有高亮不能提交整场景线"
            );
        } else {
            // 内建立方体只提交十二条模型棱，面内对角线及硬法线拆点不增加边数。
            assert_eq!(direct.diagnostics().work.submitted_lines, 257 * 12);
        }
    }
    // 全选同色可交换；单选混色走来源有序入口，悬停/清除也不重新装配几何。
    for (selected_all, selected_one, hovered_one) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
        (false, false, false),
    ] {
        for renderer in [&mut gpu, &mut direct] {
            let revision = renderer.scene_revision();
            renderer
                .apply_instance_delta(&CanvasInstanceDelta {
                    base_revision: revision,
                    revision: revision + 1,
                    updates: (0..257)
                        .map(|i| CanvasInstanceUpdate {
                            object_id: format!("part-{i}"),
                            selected: Some(selected_all || selected_one && i == 1),
                            hovered: Some(hovered_one && i == 1),
                            ..Default::default()
                        })
                        .collect(),
                })
                .unwrap();
        }
        for style in [
            CanvasDisplayStyle::Shaded,
            CanvasDisplayStyle::ShadedEdges,
            CanvasDisplayStyle::Wireframe,
        ] {
            gpu.set_display_style(style);
            direct.set_display_style(style);
            assert_eq!(
                image(&mut gpu, &device, &queue),
                image(&mut direct, &device, &queue),
                "{style:?} 全选={selected_all} 单选={selected_one} 悬停={hovered_one}"
            );
            let d = gpu.diagnostics();
            assert!(!d.scene_mesh_rebuilt);
            assert_eq!(d.uploaded_vertex_bytes + d.uploaded_index_bytes, 0);
            let mixed = selected_one || hovered_one;
            assert_eq!(gpu.scene.mesh.edges_share_tone(), !mixed);
            assert_eq!(
                d.work.compute_dispatches,
                if style == CanvasDisplayStyle::Wireframe && mixed {
                    0
                } else {
                    4
                }
            );
            let surface = u32::from(style != CanvasDisplayStyle::Wireframe);
            let edges = u32::from(!mixed && (style != CanvasDisplayStyle::Shaded || selected_all));
            assert_eq!(d.work.indirect_indexed_draw_calls, surface + edges);
            if !mixed && !selected_all && style == CanvasDisplayStyle::Shaded {
                assert_eq!(d.work.submitted_lines, 0);
                assert!(!gpu.scene.mesh.has_highlight_edges());
            }
        }
    }
}

#[test]
#[ignore = "真实 GPU：来源重排兼容帧、删增槽位复用与后续 Delta 的紧凑边界映射"]
fn bound_source_mapping_follows_reorder_and_reused_object_slots() {
    let (device, queue) = device(false);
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
    let mut scene = CanvasSceneSnapshot {
        objects: (0..3)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = [[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [-2.0, 0.0, 0.0]][i];
                object.material.inline_surface.base_color = [
                    [1.0, 0.1, 0.1, 1.0],
                    [0.1, 1.0, 0.1, 1.0],
                    [0.1, 0.1, 1.0, 1.0],
                ][i];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    };
    gpu.set_scene(&scene);
    direct.set_scene(&scene);
    assert_eq!(
        image(&mut gpu, &device, &queue),
        image(&mut direct, &device, &queue)
    );
    // 只重排快照：实例兼容路径不重建原绘制流，世界边界来源顺序却已改变。
    scene.objects.rotate_left(1);
    gpu.set_scene(&scene);
    direct.set_scene(&scene);
    assert_eq!(
        image(&mut gpu, &device, &queue),
        image(&mut direct, &device, &queue)
    );
    assert!(!gpu.diagnostics().scene_mesh_rebuilt);
    for (step, id) in ["part-1", "reused"].into_iter().enumerate() {
        if step == 1 {
            scene.objects.remove(1);
            let mut reused = CanvasSceneObject::new("reused", CanvasSceneShape::Cube);
            reused.position = [10000.0, 0.0, 0.0];
            reused.cast_shadows = false;
            scene.objects.insert(0, reused);
            gpu.set_scene(&scene);
            direct.set_scene(&scene);
            assert_eq!(
                image(&mut gpu, &device, &queue),
                image(&mut direct, &device, &queue)
            );
            assert!(gpu.diagnostics().scene_mesh_rebuilt);
        }
        for renderer in [&mut gpu, &mut direct] {
            let revision = renderer.scene_revision();
            renderer
                .apply_instance_delta(&CanvasInstanceDelta {
                    base_revision: revision,
                    revision: revision + 1,
                    updates: vec![CanvasInstanceUpdate {
                        object_id: id.into(),
                        position: Some([1.5, 0.0, 0.0]),
                        ..Default::default()
                    }],
                })
                .unwrap();
        }
        assert_eq!(
            image(&mut gpu, &device, &queue),
            image(&mut direct, &device, &queue)
        );
        assert_eq!(gpu.diagnostics().uploaded_bounds_bytes, 32);
        assert!(!gpu.diagnostics().scene_mesh_rebuilt);
        scene
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .unwrap()
            .position = [1.5, 0.0, 0.0];
    }
}
