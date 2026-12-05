//! 真实Compute候选回读；独立固定投影/球体样本检查，不将dispatch计数当作正确性。
use super::{ClusterError, ClusterPlan, ClusterView, LightClusters};
use crate::canvas::author_camera::projection::perspective_reverse_rh;
use crate::canvas_wgpu::scene::view_params::columns;
use crate::canvas_wgpu::{
    scene::gpu_tests::{runtime_support::device_with_limits, visibility::read_buffer},
    uploads::FrameUploadPool,
};
use bytemuck::{Pod, Zeroable};
use rcmg_core::Mat4;
use rcmg_game::Vec3;
use wgpu::util::DeviceExt;
pub(super) mod reverse;
use reverse::{assert_near_band_sample, NearBandSample};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct TestLight {
    pub(super) position_range: [f32; 4],
    direction_cone: [f32; 4],
    radiance_kind: [f32; 4],
    layer_masks: [u32; 4],
}

pub(super) fn light(position_range: [f32; 4]) -> TestLight {
    TestLight {
        position_range,
        direction_cone: [0.0, 0.0, -1.0, 0.8],
        radiance_kind: [1.0, 1.0, 1.0, 1.0],
        layer_masks: [u32::MAX, u32::MAX, 0, 0],
    }
}

pub(super) fn lights_buffer(device: &wgpu::Device, lights: &[TestLight]) -> wgpu::Buffer {
    let dummy = light([0.0, 0.0, 0.0, 0.1]);
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("independent 64B local light fixture"),
        contents: if lights.is_empty() {
            bytemuck::bytes_of(&dummy)
        } else {
            bytemuck::cast_slice(lights)
        },
        usage: wgpu::BufferUsages::STORAGE,
    })
}

fn encode(
    device: &wgpu::Device,
    compute: &LightClusters,
    view: &ClusterView,
    matrix: Mat4,
    pool: &mut FrameUploadPool,
) -> wgpu::CommandBuffer {
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(device).unwrap();
    uploads.replay_pending(&mut encoder);
    uploads.prepare(device, 160).unwrap();
    compute
        .write_params(&mut encoder, &mut uploads, view, columns(matrix))
        .unwrap();
    compute.encode(&mut encoder, view);
    uploads.finish(&mut encoder);
    encoder.finish()
}

pub(super) fn words(device: &wgpu::Device, queue: &wgpu::Queue, view: &ClusterView) -> Vec<u32> {
    read_buffer(device, queue, &view.mask, 0, view.plan.mask_bytes)
}

#[test]
#[ignore = "真实GPU：0/4/5/1024/1025灯、正交精确目录、部分tile及二维分派尾部"]
fn light_tiles_match_independent_orthographic_source_bits_and_dispatch_tails() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_compute_workgroups_per_dimension: 8,
            ..Default::default()
        }),
    );
    let compute = LightClusters::new(&device);
    let mut pool = FrameUploadPool::new(&device, 16 * 1024 * 1024, 16);
    for count in [0, 4, 5, 1024, 1025] {
        let lights = (0..count)
            .map(|index| {
                let position = match index % 5 {
                    0 => [-0.5, 0.5, 0.5, 0.1],
                    1 => [0.5, 0.5, 0.5, 0.1],
                    2 => [-0.5, -0.5, 0.5, 0.1],
                    3 => [0.5, -0.5, 0.5, 0.1],
                    _ => [100.0, 0.0, 0.5, 0.1],
                };
                light(position)
            })
            .collect::<Vec<_>>();
        let source = lights_buffer(&device, &lights);
        let plan = ClusterPlan::new(&device.limits(), 65, 63, count, u64::MAX).unwrap();
        let mut view = compute.create_view(&device, plan, &source).unwrap();
        for shift in [0.0, 1.0] {
            let matrix = Mat4::from_translation(Vec3::new(shift, 0.0, 0.0));
            queue.submit([encode(&device, &compute, &view, matrix, &mut pool)]);
            let actual = words(&device, &queue, &view);
            let mut expected = vec![0u32; (plan.mask_bytes / 4) as usize];
            for index in 0..count {
                let kind = index % 5;
                let tile = if shift == 0.0 {
                    match kind {
                        0 => Some(0),
                        1 => Some(1),
                        2 => Some(3),
                        3 => Some(4),
                        _ => None,
                    }
                } else {
                    match kind {
                        0 => Some(1),
                        2 => Some(4),
                        _ => None,
                    }
                };
                if let Some(tile) = tile {
                    expected[(tile * plan.words + index / 32) as usize] |= 1 << (index % 32);
                }
            }
            assert_eq!(actual, expected, "count={count} shift={shift}");
            assert!(view.reuse(plan, &source), "稳定来源不重新分配目录");
        }
    }
}

#[test]
#[ignore = "真实GPU：集中千灯、近面与眼平面、f64球样本、取消帧与容量拒绝恢复"]
fn light_tiles_preserve_camera_crossing_and_cancelled_parameter_updates() {
    let (device, queue) = device_with_limits(false, None);
    let compute = LightClusters::new(&device);
    let mut pool = FrameUploadPool::new(&device, 16 * 1024 * 1024, 16);
    let matrix = perspective_reverse_rh(60f32.to_radians(), 1.0, 0.1, 20.0);
    let lights = [
        light([0.0, 0.0, 0.0, 0.5]),
        light([0.0, 0.0, -0.12, 0.1]),
        light([-0.8, 0.25, -2.0, 0.4]),
        light([0.8, -0.25, -2.0, 0.4]),
        light([0.0, 0.0, -21.0, 0.2]),
        light([0.0, 0.0, 2.0, 0.2]),
    ];
    let source = lights_buffer(&device, &lights);
    let plan = ClusterPlan::new(&device.limits(), 96, 96, lights.len() as u32, u64::MAX).unwrap();
    let view = compute.create_view(&device, plan, &source).unwrap();
    // 三个编码未来帧共享目录，但矩阵copy在各自命令中；中间帧被丢弃。
    let first = encode(&device, &compute, &view, matrix, &mut pool);
    let cancelled = encode(&device, &compute, &view, Mat4::IDENTITY, &mut pool);
    let last = encode(&device, &compute, &view, matrix, &mut pool);
    drop(cancelled);
    queue.submit([first, last]);
    let actual = words(&device, &queue, &view);
    assert!(
        actual.iter().all(|word| word & 3 == 3),
        "眼平面及近面光体不能漏灯"
    );
    assert!(
        actual.iter().all(|word| word & (3 << 4) == 0),
        "远面外及身后灯不进入目录"
    );
    assert_sphere_samples_included(matrix, &lights, &actual, &view);
    assert_near_band_sample(
        matrix,
        &lights,
        &actual,
        &view,
        NearBandSample {
            index: 1,
            eye: [0.0; 3],
            forward: [0.0, 0.0, -1.0],
            range: [0.1, 20.0],
            depth: None,
        },
    );

    for invalid in [f32::NAN, f32::INFINITY, 1.0e20] {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut uploads = pool.begin(&device).unwrap();
        uploads.prepare(&device, 160).unwrap();
        let mut rejected = columns(matrix);
        rejected[0][0] = invalid;
        assert_eq!(
            compute.write_params(&mut encoder, &mut uploads, &view, rejected),
            Err(ClusterError::InvalidProjection)
        );
        assert_eq!(uploads.bytes, 0, "非法投影在任何参数copy前拒绝");
        uploads.finish(&mut encoder);
        drop(encoder);
        assert_eq!(
            words(&device, &queue, &view),
            actual,
            "拒绝后保留前有效目录"
        );
    }

    let dense = vec![light([0.0, 0.0, -2.0, 2.1]); 1025];
    let dense_source = lights_buffer(&device, &dense);
    let dense_plan = ClusterPlan::new(&device.limits(), 96, 96, 1025, u64::MAX).unwrap();
    assert_eq!(
        ClusterPlan::new(
            &device.limits(),
            96,
            96,
            1025,
            dense_plan.resident_bytes - 1
        ),
        Err(ClusterError::Budget)
    );
    let dense_view = compute
        .create_view(&device, dense_plan, &dense_source)
        .unwrap();
    queue.submit([encode(&device, &compute, &dense_view, matrix, &mut pool)]);
    let actual = words(&device, &queue, &dense_view);
    for tile in actual.as_chunks::<33>().0 {
        assert_eq!(&tile[..32], &[u32::MAX; 32]);
        assert_eq!(tile[32], 1, "1025灯尾word未写越界位");
    }
    queue.submit([encode(&device, &compute, &view, matrix, &mut pool)]);
    assert_sphere_samples_included(matrix, &lights, &words(&device, &queue, &view), &view);
}

/// f64采样独立球体内点，检查它能影响的屏幕tile没有假阴性；允许保守候选。
fn assert_sphere_samples_included(
    matrix: Mat4,
    lights: &[TestLight],
    masks: &[u32],
    view: &ClusterView,
) {
    let columns = columns(matrix);
    for (index, light) in lights.iter().enumerate() {
        for sample in [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ] {
            let point: [f64; 4] = std::array::from_fn(|axis| {
                if axis == 3 {
                    1.0
                } else {
                    f64::from(light.position_range[axis])
                        + sample[axis] * f64::from(light.position_range[3]) * 0.99
                }
            });
            let clip: [f64; 4] = std::array::from_fn(|axis| {
                (0..4)
                    .map(|column| f64::from(columns[column][axis]) * point[column])
                    .sum()
            });
            if clip[3] <= 0.0 {
                continue;
            }
            let ndc: [f64; 3] = std::array::from_fn(|axis| clip[axis] / clip[3]);
            if ndc[0].abs() > 1.0 || ndc[1].abs() > 1.0 || ndc[2] < 0.0 || ndc[2] > 1.0 {
                continue;
            }
            let x = (((ndc[0] * 0.5 + 0.5) * f64::from(view.plan.width)) / 32.0) as u32;
            let y = (((-ndc[1] * 0.5 + 0.5) * f64::from(view.plan.height)) / 32.0) as u32;
            let tile =
                y.min(view.plan.tiles_y - 1) * view.plan.tiles_x + x.min(view.plan.tiles_x - 1);
            let word = masks[(tile * view.plan.words + index as u32 / 32) as usize];
            assert_ne!(
                word & (1 << (index % 32)),
                0,
                "sphere sample index={index}, tile={tile}"
            );
        }
    }
}
