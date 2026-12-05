//! 完整PBR/阴影与镜像批次更新、取消、失败重试的真实设备合同。
use super::mirrored_reference::{image, same};
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate};

fn scale(renderer: &mut WgpuCanvasRenderer, value: [f32; 3]) {
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                scale: Some(value),
                ..Default::default()
            }],
        })
        .unwrap();
}

#[test]
#[ignore = "真实GPU：镜像/非均匀/双面PBR三入口及阴影对照CPU烘焙明确参考"]
fn mirrored_surface_and_shadow_match_baked_geometry_and_all_entries() {
    let (device, queue) = device(false);
    let (attribute_device, attribute_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    let mut direct = WgpuCanvasRenderer::new(&attribute_device, FORMAT, 1);
    let mut linear = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut spatial = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    let mut reference = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    for transform in [[-1.25, 0.75, 0.5], [-1.25, -0.75, 0.5]] {
        for back in [false, true] {
            let (mut scene, assets) = super::tangent_probe::fixture(transform, back, true, -1.0);
            let (mut baked_scene, baked_assets) = super::mirrored_reference::baked(transform, back);
            scene.objects[0].cast_shadows = true;
            baked_scene.objects[0].cast_shadows = true;
            for renderer in [&mut direct, &mut linear, &mut spatial] {
                renderer.set_assets(&assets);
                renderer.set_scene(&scene);
            }
            reference.set_assets(&baked_assets);
            reference.set_scene(&baked_scene);
            let actual = image(&mut linear, &device, &queue);
            let expected = image(&mut reference, &device, &queue);
            let name = format!("mirrored-scale{transform:?}-back{back}");
            super::image::save(&format!("{name}-actual"), "rgba", &actual);
            super::image::save(&format!("{name}-baked"), "rgba", &expected);
            let maximum = actual
                .iter()
                .zip(&expected)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap();
            assert!(
                maximum <= 1,
                "CPU烘焙方向f32误差仅允许1颜色量级，scale={transform:?} back={back} max={maximum}"
            );
            same(
                &actual,
                &image(&mut direct, &attribute_device, &attribute_queue),
            );
            same(&actual, &image(&mut spatial, &device, &queue));
            let shadow = super::mirrored_reference::shadow(&linear, &device, &queue);
            let baked_shadow = super::mirrored_reference::shadow(&reference, &device, &queue);
            let covered = shadow
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|v| f32::from_le_bytes(**v) < 1.0)
                .count();
            assert!(covered > 32, "阴影必须有真实几何覆盖");
            for (a, b) in shadow
                .as_chunks::<4>()
                .0
                .iter()
                .zip(baked_shadow.as_chunks::<4>().0)
            {
                assert!((f32::from_le_bytes(*a) - f32::from_le_bytes(*b)).abs() < 0.000001);
            }
            eprintln!(
                "镜像/双面 scale={transform:?} back={back} baked-max={maximum} shadow-pixels={covered}"
            );
            image(&mut linear, &device, &queue);
            assert_eq!(linear.diagnostics().scene_upload_bytes(), 0);
        }
    }
}

#[test]
#[ignore = "真实GPU：镜像符号跨越原子重装，延迟帧取消/重排/失败/材质标志及稳定帧"]
fn mirrored_sign_crossings_keep_batch_versions_and_cancelled_updates_consistent() {
    let (device, queue) = device(false);
    for spatial in [false, true] {
        let config = ProductionRendererConfig {
            gpu_spatial_visibility: spatial,
            visibility_budget_bytes: 20_000,
            ..Default::default()
        };
        let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        let (mut scene, assets) = super::tangent_probe::fixture([1.0; 3], false, true, 1.0);
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        reference.set_assets(&assets);
        let before = image(&mut renderer, &device, &queue);
        let old = renderer.scene.mesh.instances.clone();
        let mut invalid = scene.clone();
        invalid.objects[0].scale = [-1.0, 1.0, 1.0];
        for i in 0..1000 {
            invalid.objects.push(CanvasSceneObject::new(
                format!("extra-{i}"),
                CanvasSceneShape::Cube,
            ));
        }
        assert!(renderer
            .scene
            .test_update_scene(&device, &queue, &invalid, CanvasGizmoMode::Hidden)
            .is_err());
        assert_eq!(renderer.scene.mesh.instances, old);
        assert!(!renderer.scene.mesh.batches[0].mirrored);
        same(&before, &image(&mut renderer, &device, &queue));
        let mut pending = Vec::new();
        for transform in [[-1.0, 1.0, 1.0], [-1.25, 0.75, 0.5], [1.0; 3]] {
            scene.objects[0].scale = transform;
            scale(&mut renderer, transform);
            let (texture, encoder) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
            assert_eq!(renderer.scene.mesh.batches[0].mirrored, transform[0] < 0.0);
            assert_eq!(
                renderer.diagnostics().scene_mesh_rebuilt,
                transform != [-1.25, 0.75, 0.5]
            );
            reference.set_scene(&scene);
            let expected = image(&mut reference, &device, &queue);
            pending.push((texture, encoder, expected));
        }
        // 中间帧未提交，之后帧仍必须消费按各自版本排序的上传。
        let (middle_texture, middle, _) = pending.remove(1);
        drop(middle);
        drop(middle_texture);
        for (texture, encoder, expected) in pending {
            queue.submit([encoder.finish()]);
            same(&super::image::pixels(&texture, &device, &queue), &expected);
        }
        image(&mut renderer, &device, &queue);
        assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
        scene.objects[0].material.inline_surface.normal_scale = 0.25;
        let base_revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates: vec![CanvasInstanceUpdate {
                    object_id: "part".into(),
                    material_surface: Some(scene.objects[0].material.inline_surface.clone()),
                    ..Default::default()
                }],
            })
            .unwrap();
        let actual = image(&mut renderer, &device, &queue);
        assert!(!renderer.diagnostics().scene_mesh_rebuilt);
        reference.set_scene(&scene);
        same(&actual, &image(&mut reference, &device, &queue));
        // 同一主实例流的来源重排与新增批次不复用旧对象身份。
        let mut extra = scene.objects[0].clone();
        extra.id = "other".into();
        extra.position[0] = 0.4;
        extra.scale = [-1.0, 1.0, 1.0];
        scene.objects.push(extra);
        scene.objects.reverse();
        renderer.set_scene(&scene);
        reference.set_scene(&scene);
        same(
            &image(&mut renderer, &device, &queue),
            &image(&mut reference, &device, &queue),
        );
    }
}
