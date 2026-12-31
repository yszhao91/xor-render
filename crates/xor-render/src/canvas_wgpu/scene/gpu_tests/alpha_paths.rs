//! 混合覆盖状态的真实合批、可见列表与空间入口；同设备逐字节比较。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::canvas_wgpu::scene::materials::MaterialParameters;
use crate::production::RenderAlphaMode;

fn shadow(renderer: &WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mixed coverage shadow readback"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pool = crate::canvas_wgpu::uploads::FrameUploadPool::new(device, 65536, 8);
    let mut uploads = pool.begin(device).unwrap();
    let work =
        super::shadow_probe_support::draw(&renderer.scene, &mut encoder, &mut uploads, &view);
    assert!(
        work.indexed_draw_calls >= 3,
        "必须经过混合阴影PSO及材质绑定"
    );
    uploads.finish(&mut encoder);
    queue.submit([encoder.finish()]);
    super::image::bytes(&texture, device, queue, 4)
}

#[test]
#[ignore = "真实GPU：Opaque/多个Mask阈值合批，经direct/线性/空间入口主图/深度/阴影一致"]
fn production_alpha_mixed_batches_match_direct_linear_and_spatial_after_delta() {
    let (device, queue) = device(false);
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Low,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut scene, assets) = super::alpha_reference::fixture(false);
    scene.lights[0].intensity = 4.0;
    let prototype = scene.objects[0].clone();
    scene.objects = (0..7)
        .map(|i| {
            let mut object = prototype.clone();
            object.id = format!("coverage-{i}");
            object.position = if i == 6 {
                [8.0, 0.0, 0.0]
            } else {
                [(i % 3) as f32 * 2.2 - 2.2, (i / 3) as f32 * 3.0 - 1.5, 0.0]
            };
            object.scale = [0.3; 3];
            let surface = &mut object.material.inline_surface;
            surface.unlit = false;
            surface.metallic = 0.1;
            surface.roughness = 0.6;
            surface.base_color = [0.8, 0.3 + i as f32 * 0.05, 0.1, 0.6];
            if i % 3 != 0 {
                surface.alpha_mode = RenderAlphaMode::Mask;
                surface.alpha_cutoff = if i % 3 == 1 { 0.15 } else { 0.45 };
            }
            if i >= 4 {
                object.scale[0] = -0.3;
                surface.double_sided = true;
            }
            object
        })
        .collect();
    let mut renderers = [
        (
            "direct",
            WgpuCanvasRenderer::with_config(
                &device,
                FORMAT,
                1,
                ProductionRendererConfig {
                    gpu_visibility: false,
                    ..config
                },
            ),
        ),
        (
            "linear",
            WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config),
        ),
        (
            "spatial",
            WgpuCanvasRenderer::with_config(
                &device,
                FORMAT,
                1,
                ProductionRendererConfig {
                    gpu_spatial_visibility: true,
                    ..config
                },
            ),
        ),
    ];
    for (_, renderer) in &mut renderers {
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
    }
    for phase in ["initial", "delta"] {
        if phase == "delta" {
            scene.objects[1].material.inline_surface.alpha_cutoff = 0.4;
            for (_, renderer) in &mut renderers {
                let base_revision = renderer.scene_revision();
                renderer
                    .apply_instance_delta(&CanvasInstanceDelta {
                        base_revision,
                        revision: base_revision + 1,
                        updates: vec![CanvasInstanceUpdate {
                            object_id: "coverage-1".into(),
                            material_surface: Some(
                                scene.objects[1].material.inline_surface.clone(),
                            ),
                            ..Default::default()
                        }],
                    })
                    .unwrap();
            }
        }
        let mut reference = None;
        for (path, renderer) in &mut renderers {
            render_frame(renderer, &device, &queue);
            if phase == "delta" {
                let d = renderer.diagnostics();
                assert!(!d.scene_mesh_rebuilt);
                assert_eq!(
                    d.uploaded_material_parameter_bytes,
                    MaterialParameters::BYTE_SIZE
                );
                assert_eq!(d.uploaded_instance_bytes + d.uploaded_vertex_bytes, 0);
            }
            if *path != "direct" {
                assert!(renderer.diagnostics().capabilities.gpu_visibility);
                assert!(renderer.diagnostics().work.indirect_indexed_draw_calls > 0);
            }
            if *path == "spatial" {
                assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
            }
            let main = super::hdr_probe::capture(renderer, &device, &queue, config);
            let shadow = shadow(renderer, &device, &queue);
            if let Some((color, depth, light)) = &reference {
                assert_eq!(&main.final_image, color, "{phase} {path}:颜色");
                assert_eq!(&main.depth, depth, "{phase} {path}:深度");
                assert_eq!(&shadow, light, "{phase} {path}:混合阴影状态");
            }
            let name = format!("alpha-mixed-{phase}-{path}");
            super::image::save(&name, "rgba", &main.final_image);
            super::image::save(&(name.clone() + "-depth"), "depth32f", &main.depth);
            super::image::save(&(name + "-shadow"), "depth32f", &shadow);
            reference = Some((main.final_image, main.depth, shadow));
            render_frame(renderer, &device, &queue);
            assert_eq!(
                renderer.diagnostics().scene_upload_bytes(),
                0,
                "稳定帧零场景上传"
            );
            eprintln!("Alpha mixed phase={phase} path={path} PASS");
        }
    }
}
