//! Shader视线对照独立世界几何，覆盖旋转正交及切回透视。
use super::*;
use crate::canvas_scene::CanvasProjection;

#[test]
#[ignore = "真实GPU：正交视线逐像素恒定，透视视线对照实际眼点与生产VS世界位置"]
fn production_view_direction_obeys_projection_and_camera_updates() {
    for storage in [true, false] {
        let (device, queue) = device_with_limits(
            false,
            (!storage).then(|| wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }),
        );
        let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
        let (mut scene, assets) = super::hdr_numerics::fixture();
        renderer.set_assets(&assets);
        for (index, (eye, orthographic)) in [
            ([0.0, 0.0, 3.0], true),
            ([1.0, 0.5, 3.0], true),
            ([1.0, 0.5, 3.0], false),
            ([0.0, 0.0, 3.0], true),
        ]
        .into_iter()
        .enumerate()
        {
            let mut camera = scene.camera.unwrap();
            camera.position = eye;
            camera.projection = if orthographic {
                CanvasProjection::Orthographic {
                    vertical_size: 2.0,
                    near: 0.1,
                    far: 10.0,
                }
            } else {
                CanvasProjection::Perspective {
                    vertical_fov_degrees: 48.0,
                    near: 0.1,
                    far: 10.0,
                }
            };
            scene.camera = Some(camera);
            renderer.set_scene(&scene);
            render_frame(&mut renderer, &device, &queue);
            let world = super::tangent_probe_support::values(
                &renderer,
                &device,
                &queue,
                "input.world_position",
            );
            let directions = super::tangent_probe_support::values(
                &renderer,
                &device,
                &queue,
                "view_direction(input.world_position)",
            );
            super::image::save(
                &format!("projection-storage{storage}-case{index}"),
                "rgba32f",
                bytemuck::cast_slice(&directions),
            );
            let mut count = 0;
            let mut worst = 0.0_f64;
            for (position, direction) in world.iter().zip(&directions) {
                if position[3] < 0.5 {
                    continue;
                }
                let offset: [f64; 3] = std::array::from_fn(|i| {
                    f64::from(eye[i])
                        - if orthographic {
                            0.0
                        } else {
                            f64::from(position[i])
                        }
                });
                let expected = super::tangent_probe::unit(offset);
                for axis in 0..3 {
                    worst = worst.max((f64::from(direction[axis]) - expected[axis]).abs());
                }
                count += 1;
            }
            assert!(count > 200, "必须检查实际三角覆盖");
            assert!(worst < 0.000003, "storage={storage} case={index}: {worst}");
            eprintln!(
                "Projection storage={storage} case={index} ortho={orthographic} samples={count} max={worst}"
            );
        }
    }
}
