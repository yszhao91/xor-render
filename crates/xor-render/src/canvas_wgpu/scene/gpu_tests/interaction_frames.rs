//! 真实发光材质与独立对象交互标志；颜色、Alpha深度和阴影分别回读。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::production::RenderAlphaMode;

pub(super) fn apply(renderer: &mut WgpuCanvasRenderer, updates: Vec<CanvasInstanceUpdate>) {
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates,
        })
        .unwrap();
}

pub(super) fn config(path: &str) -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: path != "direct",
        gpu_spatial_visibility: path == "spatial",
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn pixels(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实GPU：发光不是悬停；四入口交互仅上传对象标志，Alpha深度/阴影保持不变"]
fn emission_and_interaction_are_independent_in_all_production_instance_paths() {
    for storage in [true, false] {
        let (device, queue) = device_with_limits(
            false,
            (!storage).then_some(wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }),
        );
        for path in if storage {
            &["direct", "linear", "spatial"][..]
        } else {
            &["direct"][..]
        } {
            let config = config(path);
            let (mut scene, assets) = super::alpha_reference::fixture(false);
            let object = &mut scene.objects[0];
            object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
            object.material.inline_surface.alpha_cutoff = 0.5;
            object.material.inline_surface.emissive_strength = 2.0;
            object.material.inline_surface.emissive_color = [0.2, 0.1, 0.05];
            let material = object.material.clone();
            let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
            renderer.set_display_style(CanvasDisplayStyle::Shaded);
            renderer.set_assets(&assets);
            renderer.set_scene(&scene);
            let initial = pixels(&mut renderer, &device, &queue);
            assert_eq!(
                renderer.diagnostics().capabilities.instance_abi_version,
                if storage { 9 } else { 7 }
            );
            assert!(!renderer.scene.mesh.has_highlight_edges());
            let base = super::hdr_probe::capture(&renderer, &device, &queue, config);
            assert!(initial == base.final_image, "真实发光不能添加高亮边线");
            let shadow = super::mirrored_reference::shadow(&renderer, &device, &queue);
            // 非边线参考附件中必须同时存在Mask存活覆盖和孔洞。
            assert!(base.depth.as_chunks::<4>().0.iter().any(|p| {
                let value = f32::from_le_bytes(*p);
                value > 0.0 && value <= 1.0
            }));
            assert!(base
                .depth
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| f32::from_le_bytes(*p) == 0.0));
            for (phase, selected) in [("hovered", false), ("selected", true)] {
                apply(
                    &mut renderer,
                    vec![CanvasInstanceUpdate {
                        object_id: "part".into(),
                        hovered: Some(true),
                        selected: Some(selected),
                        ..Default::default()
                    }],
                );
                let actual = pixels(&mut renderer, &device, &queue);
                let d = renderer.diagnostics();
                assert!(
                    !d.scene_mesh_rebuilt && !d.scene_lighting_updated && !d.scene_bounds_rebuilt
                );
                assert_eq!(
                    d.uploaded_vertex_bytes
                        + d.uploaded_index_bytes
                        + d.uploaded_material_parameter_bytes,
                    0
                );
                assert_eq!(d.uploaded_instance_bytes, if storage { 32 } else { 144 });
                assert_eq!(d.instance_records_updated, 1);
                assert!(renderer.scene.mesh.has_highlight_edges());
                assert_eq!(renderer.scene_snapshot.objects[0].material, material);
                assert!(actual != initial, "交互颜色必须由真实GPU消费");
                let main = super::hdr_probe::capture(&renderer, &device, &queue, config);
                let light = super::mirrored_reference::shadow(&renderer, &device, &queue);
                assert!(main.depth == base.depth, "交互不能改变Mask主图深度覆盖");
                assert!(light == shadow, "交互不能改变Mask阴影覆盖");
                // 与独立完整装配比对；选择+悬停的优先级应与仅选择相同。
                scene.objects[0].selected = selected;
                scene.objects[0].hovered = !selected;
                let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
                reference.set_display_style(CanvasDisplayStyle::Shaded);
                reference.set_assets(&assets);
                reference.set_scene(&scene);
                assert!(
                    actual == pixels(&mut reference, &device, &queue),
                    "交互Delta或选择优先级错误"
                );
                let name = format!("interaction-storag{storage}-{path}-{phase}");
                super::image::save(&name, "rgba", &actual);
                super::image::save(&(name.clone() + "-depth"), "depth32f", &main.depth);
                super::image::save(&(name + "-shadow"), "depth32f", &light);
                pixels(&mut renderer, &device, &queue);
                assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
                eprintln!("Interaction storage={storage} path={path} phase={phase} PASS");
            }
            super::image::save(
                &format!("interaction-storag{storage}-{path}-emissive"),
                "rgba",
                &initial,
            );
        }
    }
}
