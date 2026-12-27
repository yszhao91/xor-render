//! 在真实单采样 TAA 管线回读前后帧。每种模式单独启动进程，复用 motion 原件格式。
use super::*;
use crate::production::{ScreenAoMode, SpecularAaMode, TemporalAaMode};
use wgpu::{Features, Limits};

fn context() -> Arc<GpuContext> {
    let instance = xor_gpu::GpuInstance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |_| wgpu::DeviceDescriptor {
            required_features: Features::PRIMITIVE_INDEX
                | Features::MULTI_DRAW_INDIRECT_COUNT
                | Features::INDIRECT_FIRST_INSTANCE,
            required_limits: Limits {
                max_sampled_textures_per_shader_stage: 32,
                max_samplers_per_shader_stage: 18,
                max_bind_groups: 5,
                max_dynamic_uniform_buffers_per_pipeline_layout: 5,
                max_color_attachments: 8,
                max_color_attachment_bytes_per_sample: 88,
                ..Default::default()
            },
            ..Default::default()
        },
    ))
    .unwrap()
}

#[test]
#[ignore = "真实 Vulkan 设备，按光栅与可见性路径 分进程写入只读对照原件"]
fn wind_visibility_motion_pages() {
    use crate::production::RenderAlphaMode;
    let mode = std::env::var("XOR_RENDER_SPLIT_LIGHT").unwrap();
    assert!(matches!(
        mode.as_str(),
        "lean-all" | "lean-once" | "vb-dynamic" | "vb-spans"
    ));
    let c = context();
    let (mut scene, assets) = fixture::scene();
    // 左右两片使用不同纹理绑定和页内地址。背后的同材质片被遮挡，不能沿用上帧命令。
    scene.objects.truncate(3);
    scene.objects[0].material.inline_surface.alpha_mode = RenderAlphaMode::Opaque;
    scene.objects[0].position[0] = -1.;
    scene.objects[1].position[0] = 1.;
    scene.objects[2].position[0] = 0.5;
    scene.objects[2].position[1] = 0.4;
    let requests = fixture::requests(&scene, true);
    for lod in [false, true] {
        let config = ProductionRendererConfig {
            scene_msaa: SceneMsaaMode::Disabled,
            temporal_aa: TemporalAaMode::Taa,
            specular_aa: SpecularAaMode::GeometricAndTexture,
            screen_ao: ScreenAoMode::Ssao,
            gpu_visibility: lod,
            gpu_mesh_lod: lod,
            gpu_multi_draw: lod,
            geometry_page_bytes: 512,
            ..Default::default()
        };
        let mut r = WgpuCanvasRenderer::try_with_context(&c, FORMAT, 1, config).unwrap();
        r.set_display_style(CanvasDisplayStyle::Shaded);
        r.set_gizmo_mode(CanvasGizmoMode::Hidden);
        r.set_assets(&assets);
        r.set_scene(&scene);
        let split = r
            .scene
            .pipelines
            .split
            .as_ref()
            .expect("必须启用完整光照分离");
        assert_eq!(split.replay.is_some(), mode.starts_with("vb-"));
        for (i, t) in [0., 0.25, 0.25].into_iter().enumerate() {
            r.set_simulation_time_seconds(t).unwrap();
            let capture =
                fixture::draw(&mut r, &c, &requests, &format!("wind-{mode}-lod{lod}-{i}"));
            assert!(r.scene.mesh.geometry_pages.len() >= 2);
            let ids = (0..2048)
                .map(|index| capture.id(index))
                .collect::<std::collections::BTreeSet<_>>();
            assert!(ids.len() >= 4, "缺少背景或可见材质 {ids:?}");
            let surface = r
                .diagnostics()
                .cpu_pass_timings
                .iter()
                .find(|p| p.pass == ProductionPass::ScreenSurface)
                .unwrap()
                .work;
            assert_eq!(
                surface.compute_dispatches,
                match mode.as_str() {
                    "vb-spans" => 2,
                    "vb-dynamic" => 1,
                    _ => 0,
                }
            );
            if i == 0 {
                oracle::motion(&capture, 0., false);
            } else {
                // 前三帧 Halton(2,3) 的相邻位移（px）。暂停仿真只停止风动，采样相位继续推进。
                let (dx, dy) = if i == 1 {
                    (0.25 / 5.6 - 0.25 / 64., (1. / 3.) / 32.)
                } else {
                    (0.5 / 64., (-5. / 9.) / 32.)
                };
                for index in 0..2048 {
                    let m = capture.motion(index);
                    if capture.id(index) == 0 {
                        assert_eq!(m, [0.; 4]);
                        continue;
                    }
                    assert_eq!(&m[2..], &[1., 1.]);
                    oracle::quantized(m[0], dx);
                    oracle::quantized(m[1], dy);
                }
            }
        }
    }
}
