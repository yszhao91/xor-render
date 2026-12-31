//! 材质 Delta 在真实 Shader 上对照完整属性装配，覆盖扩容、共享拆分和低复用表。

use super::super::{
    gpu_scene::TABLE_STRIDES, instance_buffers::InstanceBuffers, materials::MaterialParameters,
};
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::production::RenderMaterialSurface;

fn delta(renderer: &mut WgpuCanvasRenderer, updates: Vec<CanvasInstanceUpdate>) {
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates,
        })
        .unwrap();
}

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实 GPU：材质共享拆分扩容、边线悬停/选择及姿态与完整属性装配图像一致"]
fn sparse_material_growth_and_combined_changes_match_full_shader_images() {
    let (device, queue) = device(false);
    let (fallback_device, fallback_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::Wireframe,
        CanvasDisplayStyle::ShadedEdges,
    ] {
        let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
        let mut fallback = WgpuCanvasRenderer::new(&fallback_device, FORMAT, 1);
        renderer.set_display_style(style);
        fallback.set_display_style(style);
        let mut scene = CanvasSceneSnapshot {
            objects: (0..2)
                .map(|i| {
                    let mut object =
                        CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                    object.position[0] = if i == 0 { -1.1 } else { 1.1 };
                    object.cast_shadows = false;
                    object
                })
                .collect(),
            ..Default::default()
        };
        renderer.set_scene(&scene);
        let before = image(&mut renderer, &device, &queue);
        let surface = RenderMaterialSurface {
            base_color: [1.0, 0.02, 0.1, 1.0],
            emissive_strength: 0.7,
            emissive_color: [0.4, 0.1, 0.0],
            unlit: true,
            ..Default::default()
        };
        scene.objects[0].material.inline_surface = surface.clone();
        delta(
            &mut renderer,
            vec![CanvasInstanceUpdate {
                object_id: "part-0".into(),
                material_surface: Some(surface),
                ..Default::default()
            }],
        );
        let incremental = image(&mut renderer, &device, &queue);
        if style == CanvasDisplayStyle::Wireframe {
            assert!(before == incremental, "发光变化不能改变纯边线交互颜色");
        } else {
            assert!(before != incremental, "数值更新必须被表面Fragment实际消费");
        }
        let d = renderer.diagnostics();
        assert!(!d.scene_mesh_rebuilt);
        assert_eq!(
            d.uploaded_material_parameter_bytes,
            MaterialParameters::BYTE_SIZE
        );
        assert_eq!(
            d.copied_material_parameter_bytes,
            MaterialParameters::BYTE_SIZE
        );
        assert_eq!(d.material_parameter_write_calls, 0);
        assert_eq!(d.uploaded_instance_bytes, TABLE_STRIDES[2]);
        assert_eq!(d.material_bind_groups_created, 1);
        assert_eq!(d.scene_buffer_reallocations, 1);
        fallback.set_scene(&scene);
        assert_eq!(
            incremental,
            image(&mut fallback, &fallback_device, &fallback_queue)
        );
        scene.objects[0].hovered = true;
        delta(
            &mut renderer,
            vec![CanvasInstanceUpdate {
                object_id: "part-0".into(),
                hovered: Some(true),
                ..Default::default()
            }],
        );
        let hovered = image(&mut renderer, &device, &queue);
        assert!(hovered != incremental, "显式悬停必须在三个显示模式下生效");
        assert_eq!(
            renderer.diagnostics().uploaded_instance_bytes,
            TABLE_STRIDES[3]
        );
        assert_eq!(renderer.diagnostics().uploaded_material_parameter_bytes, 0);
        fallback.set_scene(&scene);
        assert!(hovered == image(&mut fallback, &fallback_device, &fallback_queue));
        scene.objects[0].selected = true;
        scene.objects[0].position[1] = 0.3;
        scene.objects[0].material.inline_surface.emissive_strength = 0.0;
        delta(
            &mut renderer,
            vec![CanvasInstanceUpdate {
                object_id: "part-0".into(),
                selected: Some(true),
                position: Some(scene.objects[0].position),
                material_surface: Some(scene.objects[0].material.inline_surface.clone()),
                ..Default::default()
            }],
        );
        let combined = image(&mut renderer, &device, &queue);
        assert!(!renderer.diagnostics().scene_mesh_rebuilt);
        assert_eq!(
            renderer.diagnostics().uploaded_material_parameter_bytes,
            MaterialParameters::BYTE_SIZE
        );
        assert_eq!(
            renderer.diagnostics().uploaded_instance_bytes,
            TABLE_STRIDES[0] + TABLE_STRIDES[3]
        );
        assert_eq!(renderer.diagnostics().material_bind_groups_created, 0);
        fallback.set_scene(&scene);
        assert_eq!(
            combined,
            image(&mut fallback, &fallback_device, &fallback_queue)
        );
    }
}

#[test]
#[ignore = "真实 GPU：十万不同参数、1% 数值修改无完整装配/整表克隆/重排引用"]
fn low_reuse_hundred_thousand_parameters_update_one_percent_in_place() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let scene = CanvasSceneSnapshot {
        objects: (0..100_000)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = [(i % 1000) as f32 * 3.0, 0.0, (i / 1000) as f32 * 3.0];
                object.material.inline_surface.roughness = 0.04 + 0.9 * i as f32 / 100_000.0;
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    };
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().resident_material_parameters, 100_000);
    assert!(renderer.scene.mesh.material_parameters.is_empty());
    let mesh = renderer.scene.mesh.instances.as_ptr();
    let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
        panic!("Storage")
    };
    let parameter_state = tables.test_material_state();
    for iteration in 0..3 {
        delta(
            &mut renderer,
            (0..1000)
                .map(|i| CanvasInstanceUpdate {
                    object_id: format!("part-{i}"),
                    material_surface: Some(RenderMaterialSurface {
                        base_color: [0.2 + iteration as f32 * 0.1, i as f32 / 1000.0, 1.0, 1.0],
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .collect(),
        );
        render_frame(&mut renderer, &device, &queue);
        let d = renderer.diagnostics();
        assert!(!d.scene_mesh_rebuilt && !d.scene_bounds_rebuilt);
        assert_eq!(
            d.uploaded_vertex_bytes + d.uploaded_index_bytes + d.uploaded_instance_bytes,
            0
        );
        assert_eq!(
            d.uploaded_material_parameter_bytes,
            1000 * MaterialParameters::BYTE_SIZE
        );
        assert_eq!(d.material_parameter_write_calls, 0);
        assert_eq!(d.material_parameter_copy_commands, 1);
        assert_eq!(d.copied_material_parameter_bytes, 0);
        assert_eq!(d.scene_buffer_reallocations, 0);
        assert_eq!(d.material_bind_groups_created, 0);
        assert_eq!(d.resident_material_parameters, 100_000);
        assert_eq!(renderer.scene.mesh.instances.as_ptr(), mesh);
        let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
            unreachable!()
        };
        assert_eq!(
            tables.test_material_state(),
            parameter_state,
            "CPU 参数存储和 GPU 容量保持原位"
        );
        tables.test_material_invariants();
    }
}
