//! 真实 GPU 读回；固定单位视锥独立判定，精确验证每个批次的计数、原始引用和容量。
use super::visibility::read_buffer;
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;
use std::collections::HashSet;

#[test]
#[ignore = "真实 GPU：空场景、64/65535/65536/65537 边界、近平面、远平面与二维分派尾部"]
fn frustum_compute_outputs_exact_counts_and_original_references_at_dispatch_boundaries() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_compute_workgroups_per_dimension: 256,
            ..Default::default()
        }),
    );
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    for count in [
        0, 1, 63, 64, 65, 4095, 4096, 4097, 65535, 65536, 65537, 262143, 262144, 262145, 1_000_000,
    ] {
        let snapshot = CanvasSceneSnapshot {
            objects: (0..count)
                .map(|i| {
                    let mut object =
                        CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                    object.cast_shadows = false;
                    object.scale = [-0.1, 0.2, 0.3];
                    object.rotation_degrees = [20.0, 15.0, 35.0];
                    object.position = match i % 5 {
                        0 => [0.0, 0.0, 0.5],
                        1 => [100.0, 0.0, 0.5],
                        2 => [0.0, 0.0, -2.0],
                        3 => [0.0, 0.0, 2.0],
                        _ => [0.0, 0.0, 0.0],
                    };
                    if i + 1 == count {
                        object.position = [0.0, 0.0, 0.5];
                    }
                    object
                })
                .collect(),
            ..Default::default()
        };
        renderer.set_scene(&snapshot);
        render_frame(&mut renderer, &device, &queue);
        if count == 0 {
            assert_eq!(renderer.diagnostics().work.compute_dispatches, 0);
            continue;
        }
        let visibility = renderer.scene.visibility.as_ref().unwrap();
        let mut uploads = pool.begin(&device).unwrap();
        uploads.prepare(&device, 1024).unwrap();
        let mut encoder = device.create_command_encoder(&Default::default());
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut other_view = identity;
        other_view[3][0] = -100.0;
        visibility.test_matrix(&mut encoder, &mut uploads, 0, identity);
        visibility.test_matrix(&mut encoder, &mut uploads, 1, other_view);
        let requests = [0, 1].map(|view| RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: format!("fixed-{view}"),
            profile: RenderCanvasProfile::Scene3D,
            rect: PhysicalCanvasRect::new(0, 0, 64, 64),
            clear_color: [0.0; 4],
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
            2 * (if count <= 64 {
                3
            } else if count <= 4096 {
                4
            } else if count <= 262144 {
                5
            } else {
                6
            })
        );
        uploads.finish(&mut encoder);
        drop(uploads);
        queue.submit([encoder.finish()]);
        let (args, visible, bins, candidates) = visibility.test_outputs();
        assert_eq!(bins, 1);
        for view in 0..2 {
            let output = read_buffer(&device, &queue, args, view * 40, 20);
            let expected: HashSet<_> = (0..count)
                .filter(|&i| {
                    if view == 0 {
                        i % 5 == 0 || i % 5 == 4 || i + 1 == count
                    } else {
                        i % 5 == 1 && i + 1 != count
                    }
                })
                .map(|i| i as u32)
                .collect();
            assert_eq!(
                output,
                vec![36, expected.len() as u32, 0, 0, 0],
                "N={count} view={view}"
            );
            let edge = read_buffer(&device, &queue, args, view * 40 + 20, 20);
            assert_eq!(
                edge,
                vec![60, expected.len() as u32, 36, 0, 0],
                "边线使用独立 index ABI 并共享可见实例：N={count} view={view}"
            );
            if expected.is_empty() {
                continue;
            }
            let ids = read_buffer(
                &device,
                &queue,
                visible,
                view * u64::from(candidates) * 4,
                expected.len() as u64 * 4,
            );
            assert_eq!(
                ids.len(),
                ids.iter().collect::<HashSet<_>>().len(),
                "不能重复引用"
            );
            let mut ordered = expected.iter().copied().collect::<Vec<_>>();
            ordered.sort_unstable();
            assert_eq!(
                ids, ordered,
                "压缩必须保持原实例先后顺序：N={count} view={view}"
            );
            eprintln!(
                "有序 GPU 可见性：N={count} view={view} visible={} dispatches={}",
                output[1], work.compute_dispatches
            );
            assert_eq!(
                ids.into_iter().collect::<HashSet<_>>(),
                expected,
                "N={count} view={view}"
            );
        }
    }
}
