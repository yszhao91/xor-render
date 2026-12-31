//! 用真实挂起帧核对各类写入和收费。只测查询，不计驱动轮询、编码或提交。
use super::*;
use crate::canvas_wgpu::{resource_budget::ResourceBudget, uploads::EnvironmentSourceRows};

#[test]
#[ignore = "真实 GPU：同号不同域、重复片、未提交源和最后读者释放"]
fn pending_upload_plan_preserves_domains_and_held_copy_targets() {
    let (device, queue) = device(false);
    let texture = || {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("跨域重放目标"),
            size: wgpu::Extent3d {
                width: 32,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    };
    let (light, material, probe) = (texture(), texture(), texture());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 64,
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for count in [0, 64, 4096] {
        let tag = match count {
            0 => 1,
            64 => 11,
            _ => 21,
        };
        let src = [tag; 512];
        let mut mat = [tag + 1; 512];
        mat[256..].fill(tag + 2);
        let env_src = [tag + 3; 512];
        let mut pool = FrameUploadPool::new(&device, 1024 * 1024, 8);
        let (a, light_lease) = ResourceBudget::with_initial(512, 512);
        let (b, mat_lease) = ResourceBudget::with_initial(512, 512);
        let (c, [probe_lease, params]) = ResourceBudget::with_initial_parts(576, [512, 64]);
        assert_eq!(light_lease.id(), mat_lease.id());
        let mut first = device.create_command_encoder(&Default::default());
        let mut f = pool.begin(&device).unwrap();
        f.prepare(&device, 128 * 1024).unwrap();
        for _ in 0..count {
            f.write(&mut first, &buffer, 0, &[0; 4]);
        }
        f.write_named_parameters(&mut first, &buffer, &params, &[1; 64]);
        f.write_lightmap(&mut first, (&light, &light_lease), &src, [32, 2]);
        for y in 0..2 {
            f.write_streaming_texture_rows(
                &mut first,
                (&material, &mat_lease),
                0,
                &mat[y as usize * 256..(y as usize + 1) * 256],
                [32, 1],
                y,
            );
        }
        f.write_probe_source_rows(
            &mut first,
            &probe,
            EnvironmentSourceRows {
                full_extent: [32, 2],
                origin_y: 0,
                row_count: 2,
                data: &env_src,
            },
            &probe_lease,
        );
        f.finish(&mut first);
        drop(f);
        let mut times = Vec::new();
        for _ in 0..72 {
            let frame = pool.begin(&device).unwrap();
            let start = web_time::Instant::now();
            let named = frame.pending_named_parameter_replay();
            let env = frame.environment_replay_snapshot();
            let bytes = frame.pending_material_texture_replay_bytes();
            let materials = frame.pending_material_texture_replay_graph_writes();
            let lights = frame.pending_lightmap_replay_graph_writes();
            let probes = frame.pending_reflection_probe_replay_graph_writes();
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(named, [(params.id(), 64)]);
            assert_eq!(
                (env.source_bytes, env.parameters_bytes, bytes),
                (512, 0, 512)
            );
            assert_eq!((materials.len(), lights.len(), probes.len()), (1, 1, 1));
            assert!(materials[0].lease.same_allocation(&mat_lease));
            assert!(lights[0].lease.same_allocation(&light_lease));
            assert!(probes[0].lease().same_allocation(&probe_lease));
            times.push(elapsed);
        }
        eprintln!("replay_plan_ns {count} {times:?}");
        drop((light_lease, mat_lease, probe_lease, params));
        let mut next = device.create_command_encoder(&Default::default());
        let mut frame = pool.begin(&device).unwrap();
        frame.replay_pending(&mut next);
        assert_eq!(frame.replayed_commands, count + 5);
        frame.finish(&mut next);
        drop(frame);
        drop(first);
        queue.submit([next.finish()]);
        for (t, expected) in [(&light, src), (&material, mat), (&probe, env_src)] {
            assert_eq!(
                target_budget::support::read(t, 8, &device, &queue),
                expected
            );
        }
        let retired = pool.begin(&device).unwrap();
        assert_eq!(retired.pending_material_texture_replay_bytes(), 0);
        assert_eq!((a.used_bytes(), b.used_bytes(), c.used_bytes()), (0, 0, 0));
    }
}
