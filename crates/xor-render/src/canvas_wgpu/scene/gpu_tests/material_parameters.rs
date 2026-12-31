//! Fragment 参数拉取与真实绘制合并的同质量对照。

use super::super::{
    gpu_scene::{GpuSceneTables, TABLE_STRIDES},
    instance_buffers::InstanceBuffers,
};
use super::*;
use crate::canvas_wgpu::scene::materials::MaterialParameters;
use crate::production::{RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip};

fn tables(renderer: &WgpuCanvasRenderer) -> &GpuSceneTables {
    let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
        panic!("需要实际 Storage 入口")
    };
    tables
}

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

fn scene() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..4)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = [i as f32 * 1.3 - 1.95, 0.0, 0.0];
                object.scale = [0.85; 3];
                object.rotation_degrees = [10.0, 20.0, 15.0];
                object.material.inline_surface.base_color = [
                    [1.0, 0.1, 0.2, 1.0],
                    [0.1, 0.9, 0.2, 1.0],
                    [0.1, 0.2, 1.0, 1.0],
                    [0.8, 0.3, 0.1, 1.0],
                ][i];
                object.material.inline_surface.metallic = i as f32 * 0.3;
                object.material.inline_surface.roughness = 0.1 + i as f32 * 0.25;
                object.material.inline_surface.emissive_strength = if i == 2 { 0.4 } else { 0.0 };
                object.hovered = i == 2;
                object.material.inline_surface.unlit = i == 3;
                object
            })
            .collect(),
        lights: vec![crate::canvas_scene::CanvasSceneLight::new(
            "sun",
            crate::canvas_scene::CanvasLightKind::Directional,
        )],
        ..Default::default()
    }
}

#[test]
#[ignore = "真实 GPU：不同材质数值同组绘制，三个显示模式与逐组 Uniform 图像逐字节一致"]
fn numeric_materials_merge_draws_and_match_uniform_images() {
    let (device, queue) = device(false);
    let (attribute_device, attribute_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    let mut storage = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut fallback = WgpuCanvasRenderer::new(&attribute_device, FORMAT, 1);
    let snapshot = scene();
    storage.set_scene(&snapshot);
    fallback.set_scene(&snapshot);
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        storage.set_display_style(style);
        fallback.set_display_style(style);
        let actual = image(&mut storage, &device, &queue);
        let expected = image(&mut fallback, &attribute_device, &attribute_queue);
        assert_eq!(actual, expected, "{style:?} 必须逐字节一致");
        assert_eq!(storage.scene.mesh.batches.len(), 1);
        assert_eq!(fallback.scene.mesh.batches.len(), 4);
        let s = storage.diagnostics().work;
        let f = fallback.diagnostics().work;
        assert!(s.indexed_draw_calls < f.indexed_draw_calls);
        let main_instances = if style == CanvasDisplayStyle::Wireframe {
            0
        } else {
            4
        };
        assert_eq!(s.indirect_indexed_draw_calls, u32::from(main_instances > 0));
        assert_eq!(
            s.submitted_triangles + main_instances * 12,
            f.submitted_triangles
        );
        assert_eq!(s.submitted_lines, f.submitted_lines);
        assert_eq!(
            s.submitted_instances + main_instances,
            f.submitted_instances
        );
    }
    assert_eq!(storage.diagnostics().resident_material_parameters, 4);
    // 越界参数索引不能读取错误数值，边线选择分支也必须执行检查。
    let mut single = snapshot;
    single.objects.truncate(1);
    single.objects[0].selected = true;
    storage.set_scene(&single);
    let mut empty = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        storage.set_display_style(style);
        empty.set_display_style(style);
        image(&mut storage, &device, &queue);
        let mut reference = tables(&storage).test_reference(0);
        reference[3] = u32::MAX;
        tables(&storage).test_write_reference(&queue, 0, reference);
        assert_eq!(
            image(&mut storage, &device, &queue),
            image(&mut empty, &device, &queue)
        );
    }
}

#[test]
#[ignore = "真实 GPU：纹理资源和双面状态保留分组，跨批次参数读取与 Uniform 一致"]
fn different_textures_keep_bindings_and_first_instance_correct() {
    let (device, queue) = device(false);
    let (attribute_device, attribute_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    let assets = RenderAssetSnapshot {
        textures: [[255, 100, 20, 255], [20, 100, 255, 255]]
            .into_iter()
            .enumerate()
            .map(|(i, rgba)| RenderTextureAsset {
                cooked_bc7: None,
                mip_provenance: None,
                key: format!("texture-{i}"),
                revision: 1,
                srgb: true,
                mips: vec![RenderTextureMip {
                    width: 1,
                    height: 1,
                    rgba8: rgba.to_vec().into(),
                }],
            })
            .collect(),
        ..Default::default()
    };
    let mut snapshot = scene();
    for (i, object) in snapshot.objects.iter_mut().enumerate() {
        object.material.inline_surface.emissive_strength = 0.0;
        object.hovered = false;
        object.material.inline_textures.base_color = Some(format!("texture-{}", i % 2));
        object.material.inline_surface.double_sided = i == 3;
    }
    let mut storage = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut fallback = WgpuCanvasRenderer::new(&attribute_device, FORMAT, 1);
    storage.set_assets(&assets);
    fallback.set_assets(&assets);
    storage.set_scene(&snapshot);
    fallback.set_scene(&snapshot);
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        storage.set_display_style(style);
        fallback.set_display_style(style);
        let actual = image(&mut storage, &device, &queue);
        let expected = image(&mut fallback, &attribute_device, &attribute_queue);
        let differences = actual.iter().zip(&expected).filter(|(a, b)| a != b).count();
        assert_eq!(differences, 0, "{style:?} 的纹理/状态组必须逐字节一致");
        assert_eq!(storage.scene.mesh.batches.len(), 3);
        assert_eq!(fallback.scene.mesh.batches.len(), 4);
        assert_eq!(storage.diagnostics().resident_textures, 2);
    }
    assert!(storage.scene.mesh.edges_share_tone());
    for renderer in [&mut storage, &mut fallback] {
        let base_revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&crate::canvas_scene::CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates: vec![crate::canvas_scene::CanvasInstanceUpdate {
                    object_id: "part-2".into(),
                    selected: Some(true),
                    ..Default::default()
                }],
            })
            .unwrap();
    }
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        storage.set_display_style(style);
        fallback.set_display_style(style);
        let actual = image(&mut storage, &device, &queue);
        let expected = image(&mut fallback, &attribute_device, &attribute_queue);
        assert_eq!(
            actual.iter().zip(&expected).filter(|(a, b)| a != b).count(),
            0,
            "{style:?} 选择 Delta 后覆盖顺序必须一致"
        );
        assert!(!storage.scene.mesh.edges_share_tone());
        assert!(!storage.diagnostics().scene_mesh_rebuilt);
    }
}

#[test]
#[ignore = "真实 GPU：十万实例 1% 材质变化及连续数值编辑只写参数脏行，不重传几何/变换"]
fn hundred_thousand_instances_change_parameters_without_numeric_batch_splits() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut snapshot = CanvasSceneSnapshot {
        objects: (0..100_000)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = [(i % 1000) as f32 * 3.0, 0.0, (i / 1000) as f32 * 3.0];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    };
    renderer.set_scene(&snapshot);
    render_frame(&mut renderer, &device, &queue);
    // 首帧还要上传命名参数表的零绑定单元，后续数值编辑应复用它。
    let seed_bytes = size_of::<[u32; 4]>() as u64;
    assert_eq!(
        renderer
            .diagnostics()
            .scene_buffer_memory
            .named_parameter_capacity_bytes,
        seed_bytes
    );
    assert_eq!(
        renderer.diagnostics().uploaded_material_parameter_bytes,
        MaterialParameters::BYTE_SIZE + seed_bytes
    );
    let identity = tables(&renderer).test_reference(1000);
    for (step, roughness) in [0.1, 0.2, 0.3, 0.4].into_iter().enumerate() {
        for object in &mut snapshot.objects[..1000] {
            object.material.inline_surface.roughness = roughness;
        }
        renderer.set_scene(&snapshot);
        render_frame(&mut renderer, &device, &queue);
        let d = renderer.diagnostics();
        assert_eq!(renderer.scene.mesh.batches.len(), 1);
        assert_eq!(d.uploaded_vertex_bytes + d.uploaded_index_bytes, 0);
        assert_eq!(d.instance_records_updated, 0);
        assert_eq!(
            d.uploaded_instance_bytes,
            if step == 0 {
                1000 * TABLE_STRIDES[2]
            } else {
                0
            }
        );
        assert_eq!(
            d.uploaded_material_parameter_bytes,
            MaterialParameters::BYTE_SIZE * if step == 0 { 2 } else { 1 }
        );
        assert_eq!(d.material_parameter_write_calls, 0);
        assert_eq!(d.material_parameter_copy_commands, 1);
        assert_eq!(
            d.material_bind_groups_created,
            if step == 0 { 1 } else { 0 }
        );
        assert_eq!(d.resident_material_parameters, 2);
        assert_eq!(
            d.scene_buffer_memory.material_parameter_used_bytes,
            2 * MaterialParameters::BYTE_SIZE
        );
        assert_eq!(tables(&renderer).test_reference(1000), identity);
    }
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
}
