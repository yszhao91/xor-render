//! 真实GPU证明纯Lit选中/悬停不变色、不绘制网格线；显式模式与旧宿主仍可高亮。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasInstanceUpdate};

#[test]
#[ignore = "真实GPU：纯Lit选中/悬停像素不变，Storage与属性入口均无自动边线"]
fn lit_selection_presentation_preserves_surface_and_explicit_wire_modes() {
    for storage in [true, false] {
        let (device, queue) = device_with_limits(
            false,
            (!storage).then_some(wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }),
        );
        let (scene, assets) = super::alpha_reference::fixture(false);
        let mut renderer = WgpuCanvasRenderer::with_config(
            &device,
            FORMAT,
            1,
            super::interaction_frames::config("direct"),
        );
        assert!(renderer.interaction_highlights(), "工具宿主原默认保持");
        renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.set_interaction_highlights(false);
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        let original = super::interaction_frames::pixels(&mut renderer, &device, &queue);
        for selected in [false, true] {
            super::interaction_frames::apply(
                &mut renderer,
                vec![CanvasInstanceUpdate {
                    object_id: "part".into(),
                    selected: Some(selected),
                    hovered: Some(true),
                    ..Default::default()
                }],
            );
            let selected_pixels = super::interaction_frames::pixels(&mut renderer, &device, &queue);
            assert_eq!(selected_pixels, original, "Lit表面应保留原材质颜色");
            let diagnostics = renderer.diagnostics();
            assert_eq!(diagnostics.work.submitted_lines, 0);
            assert!(diagnostics.work.submitted_triangles > 0);
            assert!(!diagnostics.scene_mesh_rebuilt);
            assert!(
                renderer.scene.mesh.has_highlight_edges(),
                "CPU选区/悬停不得抹除"
            );
        }
        renderer.set_interaction_highlights(true);
        let highlighted = super::interaction_frames::pixels(&mut renderer, &device, &queue);
        assert_ne!(highlighted, original, "旧工具宿主仍能显式启用网格高亮");
        assert!(renderer.diagnostics().work.submitted_lines > 0);
        renderer.set_display_style(CanvasDisplayStyle::Wireframe);
        let _ = super::interaction_frames::pixels(&mut renderer, &device, &queue);
        assert!(renderer.diagnostics().work.submitted_lines > 0);
        renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
        let _ = super::interaction_frames::pixels(&mut renderer, &device, &queue);
        assert!(renderer.diagnostics().work.submitted_lines > 0);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.set_interaction_highlights(false);
        let restored = super::interaction_frames::pixels(&mut renderer, &device, &queue);
        assert_eq!(restored, original);
        assert_eq!(renderer.diagnostics().work.submitted_lines, 0);
        assert!(renderer.scene_snapshot().objects[0].selected);
    }
}
