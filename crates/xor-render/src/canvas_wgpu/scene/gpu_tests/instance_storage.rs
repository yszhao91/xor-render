//! 两种 Shader 入口的真实输出、容量预检与实例索引合同。
use super::*;
use crate::canvas_wgpu::scene::gpu_scene::TABLE_STRIDES;
use crate::canvas_wgpu::CanvasRenderError;

// 元数据按对象槽索引，引用按绘制索引。布局断言独立固定物理字节数。
pub(super) const META_BYTES: u64 = TABLE_STRIDES[3];
pub(super) const META_WORDS: usize = META_BYTES as usize / size_of::<u32>();
pub(super) const REF_WORDS: usize = TABLE_STRIDES[2] as usize / size_of::<u32>();

pub(super) fn metadata_offset(refs: &[u32], draw: usize) -> usize {
    refs[draw * REF_WORDS] as usize * META_WORDS
}

/// 交互只写一条对象元数据或一条直接属性，步长另由布局用例独立锁定。
pub(super) fn interaction_stride(storage: bool) -> u64 {
    if storage {
        META_BYTES
    } else {
        super::super::instance_binding::INSTANCE_STRIDE
    }
}

/// 独立核对实际绑定、诊断和字节步长。对象元数据含独立的 16 B 覆盖种子。
pub(super) fn assert_layout(renderer: &WgpuCanvasRenderer, storage: bool) {
    let capabilities = &renderer.diagnostics().capabilities;
    assert_eq!(
        renderer.scene.instance_buffers.storage_buffers().is_some(),
        storage
    );
    if storage {
        assert_eq!(capabilities.instance_data_access, "storage_buffer");
        assert_eq!(capabilities.instance_abi_version, 11);
        assert_eq!(TABLE_STRIDES, [112, 16, 16, 48]);
    } else {
        assert_eq!(capabilities.instance_data_access, "vertex_attributes");
        assert_eq!(capabilities.instance_abi_version, 7);
        assert_eq!(super::super::instance_binding::INSTANCE_STRIDE, 144);
    }
}

fn scene() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        lights: vec![crate::canvas_scene::CanvasSceneLight::new(
            "sun",
            crate::canvas_scene::CanvasLightKind::Directional,
        )],
        objects: (0..4)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube);
                object.position = [index as f32 * 1.5 - 2.0, 0.0, 0.0];
                object.rotation_degrees = [10.0, 20.0, 15.0];
                object.scale = [0.9, 1.2, 0.7];
                object.selected = index == 2;
                // 创建不同批次使 instance_index 的 first_instance 偏移非零。
                object.material.inline_surface.roughness = 0.2 + index as f32 * 0.15;
                object.material.inline_surface.double_sided = index % 2 == 1;
                object
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
#[ignore = "真实 GPU：Storage/直接属性的主图、阴影和边线图像一致"]
fn storage_instances_match_direct_attribute_fallback_images() {
    let snapshot = scene();
    let (storage_device, storage_queue) = device(false);
    let mut storage = WgpuCanvasRenderer::new(&storage_device, FORMAT, 1);
    storage.set_scene(&snapshot);
    assert_layout(&storage, true);
    let texture = render_frame(&mut storage, &storage_device, &storage_queue);
    let expected = super::image::pixels(&texture, &storage_device, &storage_queue);
    assert!(expected
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[0] > 64));

    let limits = wgpu::Limits {
        max_storage_buffers_per_shader_stage: 0,
        ..Default::default()
    };
    let (device, queue) = device_with_limits(false, Some(limits));
    let mut fallback = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    assert_layout(&fallback, false);
    fallback.set_scene(&snapshot);
    let texture = render_frame(&mut fallback, &device, &queue);
    let actual = super::image::pixels(&texture, &device, &queue);
    for style in [CanvasDisplayStyle::Shaded, CanvasDisplayStyle::Wireframe] {
        storage.set_display_style(style);
        fallback.set_display_style(style);
        let s = render_frame(&mut storage, &storage_device, &storage_queue);
        let f = render_frame(&mut fallback, &device, &queue);
        let s = super::image::pixels(&s, &storage_device, &storage_queue);
        let f = super::image::pixels(&f, &device, &queue);
        let count = s.iter().zip(&f).filter(|(a, b)| a != b).count();
        let max = s
            .iter()
            .zip(&f)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        eprintln!("{style:?} 图像差异：通道数={count}，最大差={max}");
        assert_eq!(count, 0, "{style:?} 的两个入口必须逐字节一致");
    }
    let differences = actual
        .iter()
        .zip(&expected)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(offset, (a, b))| (offset, *a, *b, a.abs_diff(*b)))
        .collect::<Vec<_>>();
    eprintln!(
        "实例路径图像差异：通道数={}，最大差={}，前例={:?}",
        differences.len(),
        differences
            .iter()
            .map(|(_, _, _, delta)| *delta)
            .max()
            .unwrap_or(0),
        &differences[..differences.len().min(12)]
    );
    assert!(differences.is_empty(), "两种实例入口输出不同");
}

#[test]
#[ignore = "真实 GPU：Storage 绑定容量超限在提交前失败且保留既有场景"]
fn storage_binding_size_limits_are_checked_before_scene_commit() {
    let limits = wgpu::Limits {
        max_storage_buffer_binding_size: 256,
        max_storage_buffers_per_shader_stage: 4,
        ..Default::default()
    };
    let (device, queue) = device_with_limits(false, Some(limits));
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut snapshot = scene();
    snapshot.objects.truncate(1);
    renderer.set_scene(&snapshot);
    render_frame(&mut renderer, &device, &queue);
    let original = renderer.scene.mesh.instances.clone();
    snapshot = scene();
    assert!(matches!(
        renderer.scene.test_update_scene(
            &device,
            &queue,
            &snapshot,
            crate::canvas_scene::CanvasGizmoMode::Hidden
        ),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "Xor GPU Scene transforms",
            max_bytes: 256,
            ..
        })
    ));
    assert_eq!(renderer.scene.mesh.instances, original);
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 0);
}
