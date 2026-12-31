//! 元数据标志经延迟、取消、重排、槽复用及来源切换仍属于正确对象。
use super::interaction_frames::{apply, config, pixels};
use super::*;
use crate::canvas_scene::{CanvasInstanceUpdate, CanvasSceneChangeLog};

fn update(id: &str, selected: bool, hovered: bool) -> CanvasInstanceUpdate {
    CanvasInstanceUpdate {
        object_id: id.into(),
        selected: Some(selected),
        hovered: Some(hovered),
        ..Default::default()
    }
}

#[test]
#[ignore = "真实GPU：共享材质交互元数据的延迟帧/取消/重排/身份生命周期与完整装配一致"]
fn interaction_metadata_preserves_frame_versions_and_object_identity() {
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
            let prototype = scene.objects[0].clone();
            scene.objects = ["a", "b"]
                .into_iter()
                .enumerate()
                .map(|(i, id)| {
                    let mut object = prototype.clone();
                    object.id = id.into();
                    object.scale = [0.3; 3];
                    object.position[0] = i as f32 * 2.0 - 1.0;
                    object
                })
                .collect();
            let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
            renderer.set_display_style(CanvasDisplayStyle::Shaded);
            renderer.set_assets(&assets);
            renderer.set_scene(&scene);
            pixels(&mut renderer, &device, &queue);
            assert_eq!(
                renderer.diagnostics().resident_material_parameters,
                if storage { 1 } else { 0 }
            );
            let geometry = renderer.scene.mesh.vertices.as_ptr();
            let batches = renderer.scene.mesh.batches.as_ptr();
            apply(&mut renderer, vec![update("a", false, true)]);
            let (first_image, first) =
                super::frame_snapshots::encode(&mut renderer, &device, &queue);
            assert_eq!(
                renderer.diagnostics().uploaded_instance_bytes,
                super::instance_storage::interaction_stride(storage)
            );
            scene.objects[0].hovered = true;
            let first_scene = scene.clone();
            apply(
                &mut renderer,
                vec![update("a", false, false), update("b", false, true)],
            );
            let (_, cancelled) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
            drop(cancelled);
            apply(&mut renderer, vec![update("b", true, true)]);
            let (last_image, last) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
            scene.objects[0].hovered = false;
            scene.objects[1].hovered = true;
            scene.objects[1].selected = true;
            queue.submit([first.finish(), last.finish()]);
            for (phase, texture, snapshot) in [
                ("delayed-first", first_image, first_scene),
                ("cancelled-later", last_image, scene.clone()),
            ] {
                let actual = super::image::pixels(&texture, &device, &queue);
                let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
                reference.set_display_style(CanvasDisplayStyle::Shaded);
                reference.set_assets(&assets);
                reference.set_scene(&snapshot);
                assert!(
                    actual == pixels(&mut reference, &device, &queue),
                    "{phase}元数据不能依赖已取消上传"
                );
                super::image::save(
                    &format!("interaction-lifecycle-storag{storage}-{path}-{phase}"),
                    "rgba",
                    &actual,
                );
            }
            assert_eq!(renderer.scene.mesh.vertices.as_ptr(), geometry);
            assert_eq!(renderer.scene.mesh.batches.as_ptr(), batches);
            assert_eq!(renderer.diagnostics().uploaded_material_parameter_bytes, 0);
            scene.objects.reverse();
            renderer.set_scene(&scene);
            pixels(&mut renderer, &device, &queue);
            assert!(!renderer.diagnostics().scene_mesh_rebuilt);
            // 删除带交互标记对象后复用同一对象槽，不能继承被删除者的状态。
            scene.objects.remove(0);
            let mut reused = prototype.clone();
            reused.id = "reused".into();
            reused.position = [1.0, 0.0, 0.0];
            reused.scale = [0.3; 3];
            scene.objects.insert(0, reused);
            for phase in ["reused-slot", "new-source", "hover-after-source"] {
                if phase == "new-source" {
                    let mut source = CanvasSceneChangeLog::default();
                    source.record_full();
                    renderer.sync_scene(&scene, &source).unwrap();
                } else if phase == "hover-after-source" {
                    apply(&mut renderer, vec![update("reused", false, true)]);
                    scene.objects[0].hovered = true;
                } else {
                    renderer.set_scene(&scene);
                }
                let actual = pixels(&mut renderer, &device, &queue);
                let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
                reference.set_display_style(CanvasDisplayStyle::Shaded);
                reference.set_assets(&assets);
                reference.set_scene(&scene);
                assert!(
                    actual == pixels(&mut reference, &device, &queue),
                    "{phase}交互标志串用对象身份"
                );
                if let super::super::instance_buffers::InstanceBuffers::SceneTables(tables) =
                    &renderer.scene.instance_buffers
                {
                    tables.test_interaction_invariants();
                }
                super::image::save(
                    &format!("interaction-lifecycle-storag{storage}-{path}-{phase}"),
                    "rgba",
                    &actual,
                );
            }
            pixels(&mut renderer, &device, &queue);
            assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
            eprintln!("Interaction lifecycle storage={storage} path={path} PASS");
        }
    }
}
