//! 十万实例的常驻几何及稀疏上传合同。
use super::super::instance_buffers::InstanceBuffers;
use super::*;
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "真实 GPU 专项：十万 ISM 记录，稳定帧与 1% 局部更新上传合同"]
fn hundred_thousand_real_instances_keep_geometry_and_upload_only_dirty_records() {
    let (device, queue) = device(false);
    // 上传量按同一生产ABI收费，覆盖seed等合法行扩展不能继续按旧字节常量断言。
    let strides = super::super::gpu_scene::TABLE_STRIDES;
    let material_stride = std::mem::size_of::<super::super::materials::MaterialParameters>() as u64;
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            shadow_quality: ShadowQuality::Low,
            ..Default::default()
        },
    );
    let mut scene = CanvasSceneSnapshot {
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
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(
        renderer.diagnostics().uploaded_instance_bytes,
        scene.objects.len() as u64 * strides.iter().sum::<u64>()
    );
    assert_eq!(renderer.diagnostics().visible_objects, 100_000);
    assert_eq!(renderer.diagnostics().work.indexed_draw_calls, 2);
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    scene.objects[50_000].position[1] = 2.0;
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    let one = renderer.diagnostics();
    assert!(!one.scene_mesh_rebuilt);
    assert_eq!(one.uploaded_vertex_bytes + one.uploaded_index_bytes, 0);
    assert_eq!(one.uploaded_instance_bytes, strides[0]);
    assert_eq!(one.instance_records_updated, 1);
    assert_eq!(one.instance_write_calls, 1);
    assert_eq!(one.scene_buffer_reallocations, 0);
    for object in &mut scene.objects[10_000..11_000] {
        object.selected = true;
    }
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    assert_eq!(
        renderer.diagnostics().uploaded_instance_bytes,
        1000 * strides[3]
    );
    assert_eq!(renderer.diagnostics().instance_records_updated, 1000);
    assert_eq!(renderer.diagnostics().instance_write_calls, 1);
    scene.objects[0].material.inline_surface.roughness = 0.1;
    renderer.set_scene(&scene);
    let material_frame = render_frame(&mut renderer, &device, &queue);
    assert!(renderer.diagnostics().scene_mesh_rebuilt);
    assert_eq!(renderer.diagnostics().work.indexed_draw_calls, 2);
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, strides[2]);
    // 一个对象与仍被其余99999对象引用的默认行分离，装配结果须恰为两行。
    let material_rows = 2;
    assert_eq!(
        renderer.diagnostics().resident_material_parameters,
        material_rows as u32
    );
    // 合批可重排 draw。逐行核对两类真实粗糙度和分布，无需假设作者索引等于绘制索引。
    let modified = scene.objects[0].material.inline_surface.roughness.to_bits();
    let common = scene.objects[1].material.inline_surface.roughness.to_bits();
    assert_ne!(modified, common);
    let mut modified_draws = 0;
    for draw in 0..scene.objects.len() as u32 {
        let value = renderer
            .scene
            .instance_buffers
            .material_parameters_for_draw(draw)
            .unwrap()
            .pbr[1]
            .to_bits();
        assert!(value == modified || value == common);
        modified_draws += usize::from(value == modified);
    }
    assert_eq!(modified_draws, 1);
    assert_eq!(
        renderer.diagnostics().uploaded_material_parameter_bytes,
        material_rows * material_stride
    );
    eprintln!(
        "scale objects={} object_table_strides={strides:?} stable_upload=0 pose_records=1 pose_bytes={} selected_records=1000 selected_bytes={} material_records={material_rows} material_stride={material_stride}",
        scene.objects.len(),
        strides[0],
        1000 * strides[3],
    );
    // 临时mesh目录已经退役，故障原子性须核当前GPU表身份、容量与实际图像。
    let previous_pixels = super::image::pixels(&material_frame, &device, &queue);
    let previous_memory = (
        renderer.scene.instance_buffers.material_memory(),
        renderer.scene.instance_buffers.used_bytes(),
        renderer.scene.instance_buffers.capacity_bytes(),
    );
    let previous_references = match &renderer.scene.instance_buffers {
        InstanceBuffers::SceneTables(tables) => {
            assert_eq!(tables.test_object_count(), scene.objects.len());
            tables.test_material_invariants();
            (0..scene.objects.len())
                .map(|draw| tables.test_reference(draw))
                .collect::<Vec<_>>()
        }
        _ => panic!("十万实例专项必须使用真实GPU对象表"),
    };
    // 非可逆输入直接交原资源事务，不能把坏输入排进正常工作台快照。
    scene.objects[0].scale = [0.0; 3];
    let failure = renderer
        .scene
        .test_update_scene(
            &device,
            &queue,
            &scene,
            crate::canvas_scene::CanvasGizmoMode::Hidden,
        )
        .unwrap_err();
    assert!(
        matches!(failure, CanvasRenderError::InvalidSceneInstance { object_id, .. }
        if object_id == scene.objects[0].id)
    );
    assert_eq!(
        (
            renderer.scene.instance_buffers.material_memory(),
            renderer.scene.instance_buffers.used_bytes(),
            renderer.scene.instance_buffers.capacity_bytes(),
        ),
        previous_memory
    );
    match &renderer.scene.instance_buffers {
        InstanceBuffers::SceneTables(tables) => {
            tables.test_material_invariants();
            assert_eq!(tables.test_object_count(), previous_references.len());
            for (draw, previous) in previous_references.into_iter().enumerate() {
                assert_eq!(tables.test_reference(draw), previous);
            }
        }
        _ => panic!("失败输入不得替换已安装对象表"),
    }
    let recovered = render_frame(&mut renderer, &device, &queue);
    assert_eq!(
        super::image::pixels(&recovered, &device, &queue),
        previous_pixels
    );
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
}
