//! 实际XY/Z目录回读、边界和生命周期；默认策略保持关闭，性能另测。
use super::depth_gpu_support::{assert_samples, encode};
use super::gpu_tests::reverse::{NearBandSample, assert_near_band_sample};
use super::gpu_tests::{light, lights_buffer, words};
use super::{ClusterError, ClusterPlan, DepthParams, LightClusters};
use crate::canvas::author_camera::projection::{orthographic_reverse_rh, perspective_reverse_rh};
use crate::canvas_wgpu::{
    scene::{
        gpu_tests::{runtime_support::device_with_limits, visibility::read_buffer},
        view_params::columns,
    },
    uploads::FrameUploadPool,
};

#[test]
#[ignore = "真实GPU：1025灯正交精确Z目录、source word尾部、二维分派及XY未变化"]
fn depth_directory_has_exact_source_words_without_replicating_xy() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_compute_workgroups_per_dimension: 8,
            ..Default::default()
        }),
    );
    let compute = LightClusters::new(&device);
    let mut pool = FrameUploadPool::new(&device, 16 * 1024 * 1024, 16);
    let lights = (0..1025)
        .map(|index| light([0.0, 0.0, -(index % 32) as f32 - 0.6, 0.01]))
        .collect::<Vec<_>>();
    let source = lights_buffer(&device, &lights);
    let plan = ClusterPlan::new_depth(&device.limits(), 64, 64, 1025, u64::MAX, true).unwrap();
    let view = compute.create_view(&device, plan, &source).unwrap();
    let depth = DepthParams::new(
        [0.0; 3],
        [0.0, 0.0, -1.0],
        0.1,
        32.1,
        true,
        plan.z_first_word,
    )
    .unwrap();
    let matrix = orthographic_reverse_rh(2.0, 1.0, 0.1, 32.1);
    queue.submit([encode(
        &device,
        &compute,
        &view,
        matrix,
        Some(depth),
        &mut pool,
    )]);
    let actual = words(&device, &queue, &view);
    let mut expected = vec![0u32; (plan.mask_bytes / 4) as usize];
    for index in 0..1025_u32 {
        let slice = index % 32;
        for tile in 0..4 {
            expected[(tile * plan.words + index / 32) as usize] |= 1 << (index % 32);
        }
        for z in slice.saturating_sub(1)..=(slice + 1).min(31) {
            expected[(plan.z_first_word + z * plan.words + index / 32) as usize] |=
                1 << (index % 32);
        }
    }
    assert_eq!(actual, expected);
    assert!(assert_samples(matrix, depth, &lights, &actual, &view) > 7000);
    let xy_plan = ClusterPlan::new(&device.limits(), 64, 64, 1025, u64::MAX).unwrap();
    let xy = compute.create_view(&device, xy_plan, &source).unwrap();
    queue.submit([encode(&device, &compute, &xy, matrix, None, &mut pool)]);
    assert_eq!(
        &actual[..plan.z_first_word as usize],
        words(&device, &queue, &xy)
    );
}

#[test]
#[ignore = "真实GPU：透视log/正交linear far100000，每slice边界±ULP、near/eye/far球及f64贡献样本"]
fn depth_boundaries_and_large_far_never_remove_contributing_sphere_samples() {
    let (device, queue) = device_with_limits(false, None);
    let compute = LightClusters::new(&device);
    let mut pool = FrameUploadPool::new(&device, 16 * 1024 * 1024, 16);
    for orthographic in [false, true] {
        let near = 0.1_f32;
        let far = 100000.0_f32;
        let mut lights = Vec::new();
        for boundary in 1..32 {
            let depth = if orthographic {
                f64::from(near) + (f64::from(far) - f64::from(near)) * f64::from(boundary) / 32.0
            } else {
                (f64::from(near).log2()
                    + (f64::from(far).log2() - f64::from(near).log2()) * f64::from(boundary) / 32.0)
                    .exp2()
            } as f32;
            for value in [
                f32::from_bits(depth.to_bits() - 1),
                depth,
                f32::from_bits(depth.to_bits() + 1),
            ] {
                lights.push(light([0.0, 0.0, -value, 0.01]));
            }
        }
        // 此球及指定内部点位于作者near与旧GL透视0..1近端之间，不允许oracle跳过。
        let near_band_index = lights.len();
        lights.push(light([0.0, 0.0, -near * 1.5, near * 0.05]));
        lights.extend([
            light([0.0, 0.0, -near, 0.02]),
            light([0.0, 0.0, -far, 0.02]),
            light([0.0, 0.0, 0.0, 0.2]),
            light([0.0, 0.0, 0.05, 0.2]),
            light([0.0, 0.0, -far - 1.0, 2.0]),
            light([0.0, 0.0, -far * 0.5, far]),
        ]);
        let source = lights_buffer(&device, &lights);
        let plan = ClusterPlan::new_depth(
            &device.limits(),
            65,
            63,
            lights.len() as u32,
            u64::MAX,
            true,
        )
        .unwrap();
        let view = compute.create_view(&device, plan, &source).unwrap();
        let depth = DepthParams::new(
            [0.0; 3],
            [0.0, 0.0, -1.0],
            near,
            far,
            orthographic,
            plan.z_first_word,
        )
        .unwrap();
        let matrix = if orthographic {
            orthographic_reverse_rh(2.0, 1.0, near, far)
        } else {
            perspective_reverse_rh(60_f32.to_radians(), 65.0 / 63.0, near, far)
        };
        queue.submit([encode(
            &device,
            &compute,
            &view,
            matrix,
            Some(depth),
            &mut pool,
        )]);
        let actual = words(&device, &queue, &view);
        assert!(assert_samples(matrix, depth, &lights, &actual, &view) > 500);
        assert_near_band_sample(
            matrix,
            &lights,
            &actual,
            &view,
            NearBandSample {
                index: near_band_index,
                eye: [0.0; 3],
                forward: [0.0, 0.0, -1.0],
                range: [near, far],
                depth: Some(depth),
            },
        );
        // 最大range灯必须在所有切片；近面前/eye后中心灯只要球能影响可见点就不能丢。
        let all = lights.len() - 1;
        for slice in 0..32 {
            let bits = actual[plan.z_first_word as usize + slice * plan.words as usize + all / 32];
            assert_ne!(bits & (1 << (all % 32)), 0);
        }
    }
}

#[test]
#[ignore = "真实GPU：XY/Z模式切换、取消矩阵、目录扩容、错误offset拒绝后恢复及完整清零"]
fn depth_mode_growth_and_cancelled_views_keep_their_own_parameter_bytes() {
    let (device, queue) = device_with_limits(false, None);
    let compute = LightClusters::new(&device);
    let mut pool = FrameUploadPool::new(&device, 16 * 1024 * 1024, 16);
    let lights = (0..65)
        .map(|index| light([0.0, 0.0, -(index % 32) as f32 - 0.6, 0.01]))
        .collect::<Vec<_>>();
    let source = lights_buffer(&device, &lights);
    let xy_plan = ClusterPlan::new(&device.limits(), 64, 64, 65, u64::MAX).unwrap();
    let xyz_plan = ClusterPlan::new_depth(&device.limits(), 64, 64, 65, u64::MAX, true).unwrap();
    let mut view = compute.create_view(&device, xy_plan, &source).unwrap();
    let matrix = orthographic_reverse_rh(2.0, 1.0, 0.1, 32.1);
    let first = encode(&device, &compute, &view, matrix, None, &mut pool);
    assert!(!view.reuse(xyz_plan, &source), "Z尾部增加不能沿用不足容量");
    let mut xyz = compute.create_view(&device, xyz_plan, &source).unwrap();
    let depth = DepthParams::new(
        [0.0; 3],
        [0.0, 0.0, -1.0],
        0.1,
        32.1,
        true,
        xyz_plan.z_first_word,
    )
    .unwrap();
    let cancelled_depth = DepthParams::new(
        [0.0, 0.0, 10.0],
        [0.0, 0.0, -1.0],
        0.1,
        32.1,
        true,
        xyz_plan.z_first_word,
    )
    .unwrap();
    let cancelled = encode(
        &device,
        &compute,
        &xyz,
        matrix,
        Some(cancelled_depth),
        &mut pool,
    );
    let last = encode(&device, &compute, &xyz, matrix, Some(depth), &mut pool);
    drop(cancelled);
    queue.submit([first, last]);
    let actual = words(&device, &queue, &xyz);
    assert!(assert_samples(matrix, depth, &lights, &actual, &xyz) > 400);
    assert_eq!(
        &actual[..xyz_plan.z_first_word as usize],
        words(&device, &queue, &view)
    );
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(&device).unwrap();
    uploads.prepare(&device, 160).unwrap();
    let mut wrong = depth;
    wrong.grid[1] += 1;
    assert_eq!(
        compute.write_depth_params(
            &mut encoder,
            &mut uploads,
            &xyz,
            columns(matrix),
            Some(wrong)
        ),
        Err(ClusterError::InvalidDepth)
    );
    assert_eq!(uploads.bytes, 0);
    uploads.finish(&mut encoder);
    drop(encoder);
    assert_eq!(words(&device, &queue, &xyz), actual);
    assert!(xyz.reuse(xy_plan, &source));
    queue.submit([encode(&device, &compute, &xyz, matrix, None, &mut pool)]);
    let cleared = read_buffer(&device, &queue, &xyz.mask, 0, xyz.mask.size());
    assert!(
        cleared[xy_plan.z_first_word as usize * 4..]
            .iter()
            .all(|word| *word == 0),
        "关闭模式必须清除保留容量中的旧Z位"
    );
    assert!(xyz.reuse(xyz_plan, &source));
    queue.submit([encode(
        &device,
        &compute,
        &xyz,
        matrix,
        Some(depth),
        &mut pool,
    )]);
    assert_eq!(words(&device, &queue, &xyz), actual);
}
