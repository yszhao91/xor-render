//! Alpha阈值数值Delta、模式重分组、取消及明确拒绝保护已有帧。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::canvas_wgpu::scene::materials::MaterialParameters;
use crate::production::{RenderAlphaMode, RenderMaterialSurface};

fn apply(renderer: &mut WgpuCanvasRenderer, surface: RenderMaterialSurface) {
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                material_surface: Some(surface),
                ..Default::default()
            }],
        })
        .unwrap();
}
fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实GPU：Alpha参数Delta/模式重分组/三延迟帧取消，拒绝非法阈值"]
fn production_alpha_changes_and_cancelled_frames_preserve_correct_material_versions() {
    let (device, queue) = device(false);
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut scene, assets) = super::alpha_reference::fixture(false);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let opaque = image(&mut renderer, &device, &queue);
    let mut surface = scene.objects[0].material.inline_surface.clone();
    surface.alpha_mode = RenderAlphaMode::Mask;
    surface.alpha_cutoff = 0.5;
    apply(&mut renderer, surface.clone());
    let masked = image(&mut renderer, &device, &queue);
    assert!(renderer.diagnostics().scene_mesh_rebuilt);
    assert_ne!(opaque, masked);
    surface.alpha_cutoff = 0.8;
    apply(&mut renderer, surface.clone());
    image(&mut renderer, &device, &queue);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    assert_eq!(
        renderer.diagnostics().uploaded_material_parameter_bytes,
        MaterialParameters::BYTE_SIZE
    );
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 0);
    assert_eq!(renderer.diagnostics().uploaded_vertex_bytes, 0);
    surface.alpha_cutoff = 0.7;
    apply(&mut renderer, surface.clone());
    let (_, first) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    surface.alpha_mode = RenderAlphaMode::Opaque;
    apply(&mut renderer, surface.clone());
    let (_, cancelled) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    drop(cancelled);
    surface.alpha_mode = RenderAlphaMode::Mask;
    surface.alpha_cutoff = 0.2;
    apply(&mut renderer, surface.clone());
    let (last, last_encoder) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    queue.submit([first.finish(), last_encoder.finish()]);
    let delayed = super::image::pixels(&last, &device, &queue);
    scene.objects[0].material.inline_surface = surface.clone();
    let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    reference.set_display_style(CanvasDisplayStyle::Shaded);
    reference.set_assets(&assets);
    reference.set_scene(&scene);
    assert_eq!(delayed, image(&mut reference, &device, &queue));
    for (mode, cutoff, reason) in [
        (RenderAlphaMode::Mask, -1.0, "Mask alpha_cutoff必须非负"),
        (RenderAlphaMode::Mask, f32::NAN, "材质参数必须是有限数值"),
        (
            RenderAlphaMode::Mask,
            f32::INFINITY,
            "材质参数必须是有限数值",
        ),
    ] {
        let mut rejected = scene.clone();
        rejected.objects[0].material.inline_surface.alpha_mode = mode;
        rejected.objects[0].material.inline_surface.alpha_cutoff = cutoff;
        let before = renderer.scene.mesh.material_parameters.clone();
        assert!(
            matches!(renderer.scene.test_update_scene(&device,&queue,&rejected,CanvasGizmoMode::Hidden),
            Err(crate::canvas_wgpu::CanvasRenderError::InvalidSceneMaterial {reason:r}) if r==reason)
        );
        assert_eq!(renderer.scene.mesh.material_parameters, before);
        assert_eq!(image(&mut renderer, &device, &queue), delayed);
    }
    super::image::save("alpha-delayed-cancelled-material", "rgba", &delayed);
    image(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
}
