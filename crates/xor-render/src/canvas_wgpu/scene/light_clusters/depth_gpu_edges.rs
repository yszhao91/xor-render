//! 非默认相机与数值退化域的实际GPU目录；只验证保守性，不代表生产图像验收。
use super::depth_gpu_support::{assert_samples, encode};
use super::gpu_tests::reverse::{assert_near_band_sample, NearBandSample};
use super::gpu_tests::{light, lights_buffer, words};
use super::{ClusterPlan, DepthParams, LightClusters};
use crate::canvas::author_camera::projection::{orthographic_reverse_rh, perspective_reverse_rh};
use crate::canvas_wgpu::{
    scene::gpu_tests::runtime_support::device_with_limits, uploads::FrameUploadPool,
};
use rcmg_core::Mat4;
use rcmg_game::Vec3;

#[test]
#[ignore = "真实GPU：旋转/顶视相机的真实线性视深度、透视log/正交linear及候选稀疏性"]
fn depth_rotated_cameras_use_world_eye_plane_and_preserve_visible_sphere_samples() {
    let (device, queue) = device_with_limits(false, None);
    let compute = LightClusters::new(&device);
    let mut pool = FrameUploadPool::new(&device, 16 * 1024 * 1024, 16);
    let eye = Vec3::new(2.0, 3.0, 4.0);
    for (forward, up) in [
        (Vec3::new(0.6, 0.0, -0.8), Vec3::Y),
        (Vec3::new(0.0, -1.0, 0.0), -Vec3::Z),
    ] {
        let lights = (0..65)
            .map(|index| {
                let distance = if index == 0 {
                    0.15
                } else {
                    (index % 32) as f32 + 0.6
                };
                let position = eye + forward * distance;
                light([position.x, position.y, position.z, 0.01])
            })
            .collect::<Vec<_>>();
        let source = lights_buffer(&device, &lights);
        let plan = ClusterPlan::new_depth(&device.limits(), 64, 64, 65, u64::MAX, true).unwrap();
        let view = compute.create_view(&device, plan, &source).unwrap();
        for orthographic in [false, true] {
            let depth = DepthParams::new(
                [eye.x, eye.y, eye.z],
                [forward.x, forward.y, forward.z],
                0.1,
                32.1,
                orthographic,
                plan.z_first_word,
            )
            .unwrap();
            let projection = if orthographic {
                orthographic_reverse_rh(2.0, 1.0, 0.1, 32.1)
            } else {
                perspective_reverse_rh(60_f32.to_radians(), 1.0, 0.1, 32.1)
            };
            let matrix = projection * Mat4::look_at_rh(eye, eye + forward, up);
            queue.submit([encode(
                &device,
                &compute,
                &view,
                matrix,
                Some(depth),
                &mut pool,
            )]);
            let actual = words(&device, &queue, &view);
            assert!(assert_samples(matrix, depth, &lights, &actual, &view) > 400);
            assert_near_band_sample(
                matrix,
                &lights,
                &actual,
                &view,
                NearBandSample {
                    index: 0,
                    eye: [eye.x, eye.y, eye.z],
                    forward: [forward.x, forward.y, forward.z],
                    range: [0.1, 32.1],
                    depth: Some(depth),
                },
            );
            let z_bits: u32 = actual[plan.z_first_word as usize..]
                .iter()
                .map(|word| word.count_ones())
                .sum();
            assert!(
                z_bits > 65 && z_bits < 65 * 32,
                "应保守扩张且仍筛除部分深度"
            );
        }
    }
}

#[test]
#[ignore = "真实GPU：极窄slice映射域和大坐标误差回退完整Z目录，不以相邻一格冒充保守性"]
fn depth_narrow_mapping_and_large_coordinate_error_fall_back_to_all_slices() {
    let (device, queue) = device_with_limits(false, None);
    let compute = LightClusters::new(&device);
    let mut pool = FrameUploadPool::new(&device, 16 * 1024 * 1024, 16);
    for (eye, forward, near, far, position) in [
        (
            [0.0; 3],
            [0.0, 0.0, -1.0],
            1.0,
            1.00001,
            [0.0, 0.0, -1.000005],
        ),
        (
            [1.0e12, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            0.1,
            100.0,
            [1.0e12, 0.0, 0.0],
        ),
    ] {
        // 第二组只隔离深度算术保守回退；identity不是该相机生产投影，不能据此声称大世界已完成。
        let lights = [light([position[0], position[1], position[2], 0.01])];
        let source = lights_buffer(&device, &lights);
        let plan = ClusterPlan::new_depth(&device.limits(), 64, 64, 1, u64::MAX, true).unwrap();
        let view = compute.create_view(&device, plan, &source).unwrap();
        for orthographic in [false, true] {
            let depth =
                DepthParams::new(eye, forward, near, far, orthographic, plan.z_first_word).unwrap();
            queue.submit([encode(
                &device,
                &compute,
                &view,
                Mat4::IDENTITY,
                Some(depth),
                &mut pool,
            )]);
            let actual = words(&device, &queue, &view);
            assert_eq!(&actual[plan.z_first_word as usize..], &[1_u32; 32]);
        }
    }
}
