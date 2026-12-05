//! 真实 GPU 空间访问计数及输出，验证 0/1/99/100% 可见与百万有序尾部。
use super::visibility::read_buffer;
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实 GPU：空间 BVH 实际裁剪、百万候选、四视图和稳定间接参数"]
fn spatial_traversal_prunes_world_tests_and_keeps_exact_ordered_outputs() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_compute_workgroups_per_dimension: 256,
            ..Default::default()
        }),
    );
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
    for count in [0, 1, 63, 64, 65, 255, 256, 257, 4097, 65537, 1_000_000] {
        renderer.set_scene(&CanvasSceneSnapshot {
            objects: (0..count)
                .map(|i| {
                    let mut object =
                        CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                    object.scale = [-0.1, 0.2, 0.3];
                    object.position = [
                        if i % 100 == 0 || i + 1 == count {
                            0.0
                        } else {
                            1000.0
                        },
                        0.0,
                        0.5,
                    ];
                    object.cast_shadows = false;
                    object
                })
                .collect(),
            ..Default::default()
        });
        render_frame(&mut renderer, &device, &queue);
        if count == 0 {
            assert_eq!(renderer.diagnostics().work.compute_dispatches, 0);
            continue;
        }
        let visibility = renderer.scene.visibility.as_ref().unwrap();
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut matrices = [identity; 4];
        matrices[1][3][0] = -1000.0;
        matrices[2][3][0] = 1000000.0;
        matrices[3][0][0] = 0.0005;
        let mut uploads = pool.begin(&device).unwrap();
        uploads.prepare(&device, 1024).unwrap();
        let mut encoder = device.create_command_encoder(&Default::default());
        let requests = [0, 1, 2, 3].map(|view| {
            visibility.test_matrix(&mut encoder, &mut uploads, view, matrices[view as usize]);
            RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                view_camera: None,
                id: format!("space-{view}"),
                profile: RenderCanvasProfile::Scene3D,
                rect: PhysicalCanvasRect::new(0, 0, 64, 64),
                clear_color: [0.0; 4],
            }
        });
        let work = visibility.encode(
            &device,
            &mut encoder,
            &mut uploads,
            &renderer.scene.instance_buffers,
            &requests,
            None,
        );
        assert_eq!(
            work.compute_dispatches,
            4 * if count <= 64 {
                4
            } else if count <= 4096 {
                5
            } else if count <= 262144 {
                6
            } else {
                7
            }
        );
        uploads.finish(&mut encoder);
        drop(uploads);
        queue.submit([encoder.finish()]);
        let (args, visible, bins, candidates) = visibility.test_outputs();
        assert_eq!(bins, 1);
        for view in 0..4 {
            let expected = (0..count as u32)
                .filter(|&i| match view {
                    0 => i % 100 == 0 || i + 1 == count as u32,
                    1 => i % 100 != 0 && i + 1 != count as u32,
                    2 => false,
                    _ => true,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                read_buffer(&device, &queue, args, u64::from(view) * 40, 40),
                [
                    36,
                    expected.len() as u32,
                    0,
                    0,
                    0,
                    60,
                    expected.len() as u32,
                    36,
                    0,
                    0
                ]
            );
            if !expected.is_empty() {
                assert_eq!(
                    read_buffer(
                        &device,
                        &queue,
                        visible,
                        u64::from(view) * u64::from(candidates) * 4,
                        expected.len() as u64 * 4
                    ),
                    expected,
                    "空间排列不能改变原引用顺序"
                );
            }
            let (scratch, offset, bytes) = visibility.test_spatial_stats(view);
            let rows = read_buffer(&device, &queue, scratch, offset, bytes);
            let totals: [u64; 4] = core::array::from_fn(|column| {
                rows.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|row| u64::from(row[column]))
                    .sum()
            });
            assert_eq!(totals[3], 0, "正常拓扑不应溢出/回退");
            if view == 2 {
                assert_eq!(totals[0], rows.len() as u64 / 4);
                assert_eq!(totals[1] + totals[2], 0, "根裁剪后不应检查百万对象");
            }
            if view == 3 {
                assert_eq!(totals[2], count as u64);
            }
            if view == 0 && count >= 65537 {
                assert!(
                    totals[2] < count as u64 / 20,
                    "少量可见时应真实减少对象检查"
                );
            }
            eprintln!(
                "空间 GPU：N={count} view={view} visible={} nodes={} leaves={} candidates={} fallback={}",
                expected.len(),
                totals[0],
                totals[1],
                totals[2],
                totals[3]
            );
        }
    }
}

#[test]
#[ignore = "真实 GPU：实际七 Storage 配额仍能线性消费，报告空间降级"]
fn spatial_request_degrades_to_real_linear_path_at_seven_storage_buffers() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 7,
            ..Default::default()
        }),
    );
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    renderer.set_scene(&CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    });
    render_frame(&mut renderer, &device, &queue);
    let d = renderer.diagnostics();
    assert!(d.capabilities.gpu_visibility);
    assert!(!d.capabilities.gpu_spatial_visibility);
    assert!(d
        .capabilities
        .degradations
        .iter()
        .any(|reason| reason.contains("空间遍历")));
    assert_eq!(d.work.compute_dispatches, 3);
    assert!(d.work.indirect_indexed_draw_calls > 0);
    assert_eq!(d.scene_buffer_memory.spatial_capacity_bytes, 0);
}
