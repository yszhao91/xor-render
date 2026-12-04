//! 可见性必须验证 GPU 生成参数及颜色附件，不能只检查 dispatch 次数。
use super::*;

pub(in crate::canvas_wgpu::scene) fn read_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: &wgpu::Buffer,
    offset: u64,
    size: u64,
) -> Vec<u32> {
    let target = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("visibility ABI readback"),
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(source, offset, &target, 0, size);
    let (sender, receiver) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&target, wgpu::MapMode::Read, .., move |result| {
        sender.send(result).unwrap();
    });
    queue.submit([encoder.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    receiver
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    let values = bytemuck::cast_slice::<u8, u32>(&target.slice(..).get_mapped_range()).to_vec();
    target.unmap();
    values
}

fn profile(profile: RenderCanvasProfile, x: u32, width: u32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: format!("view-{x}"),
        profile,
        rect: PhysicalCanvasRect::new(x, 0, width, 64),
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }
}

fn multi_frame(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let (texture, encoder) = super::frame_snapshots::encode(renderer, device, queue);
    // 先丢弃单视口编码，覆盖取消后再由三个不同宽高比视图生成真实输出。
    drop(encoder);
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer
        .render(
            WgpuCanvasTarget {
                device,
                queue,
                encoder: &mut encoder,
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[
                profile(RenderCanvasProfile::Game, 0, 32),
                profile(RenderCanvasProfile::Scene3D, 32, 16),
                profile(RenderCanvasProfile::Cad, 48, 16),
            ],
        )
        .unwrap();
    queue.submit([encoder.finish()]);
    super::image::pixels(&texture, device, queue)
}

#[test]
#[ignore = "真实 GPU：两个独立可见列表、CAD 有序路径、阴影与直接光栅图像逐字节对照"]
fn indirect_main_views_match_direct_images_and_keep_cad_shadow_order() {
    let (device, queue) = device(false);
    let mut scene = CanvasSceneSnapshot::default();
    for (id, shape, position) in [
        ("cube", CanvasSceneShape::Cube, [-1.4, 0.0, 0.0]),
        ("sphere", CanvasSceneShape::Sphere, [1.4, 0.0, 0.0]),
        ("plane", CanvasSceneShape::Plane, [0.0, -1.4, 0.0]),
        ("outside", CanvasSceneShape::Cube, [10000.0, 0.0, 0.0]),
    ] {
        let mut object = CanvasSceneObject::new(id, shape);
        object.position = position;
        object.rotation_degrees = [15.0, 25.0, 10.0];
        object.scale = [-0.5, 1.1, 0.8];
        object.selected = id == "sphere";
        object.material.inline_surface.roughness = if id == "cube" { 0.1 } else { 0.8 };
        scene.objects.push(object);
    }
    let mut gpu = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut direct = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_visibility: false,
            ..Default::default()
        },
    );
    gpu.set_scene(&scene);
    direct.set_scene(&scene);
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        gpu.set_display_style(style);
        direct.set_display_style(style);
        assert_eq!(
            multi_frame(&mut gpu, &device, &queue),
            multi_frame(&mut direct, &device, &queue),
            "{style:?}"
        );
        assert_eq!(
            gpu.diagnostics().work.compute_dispatches,
            if style == CanvasDisplayStyle::Wireframe {
                0
            } else {
                6
            }
        );
        assert_eq!(direct.diagnostics().work.compute_dispatches, 0);
        assert_eq!(
            gpu.diagnostics().work.submitted_lines,
            direct.diagnostics().work.submitted_lines
        );
        if style != CanvasDisplayStyle::Wireframe {
            assert!(gpu.diagnostics().work.indirect_indexed_draw_calls > 0);
        }
    }
    // 已有对象表仍可用而第六个 Storage 配额未获准时，主图必须完整降级。
    let (small, small_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 4,
            ..Default::default()
        }),
    );
    let mut fallback = WgpuCanvasRenderer::new(&small, FORMAT, 1);
    fallback.set_scene(&scene);
    fallback.set_display_style(CanvasDisplayStyle::Shaded);
    direct.set_display_style(CanvasDisplayStyle::Shaded);
    assert_eq!(
        multi_frame(&mut fallback, &small, &small_queue),
        multi_frame(&mut direct, &device, &queue)
    );
    assert!(!fallback.diagnostics().capabilities.gpu_visibility);
    assert_eq!(fallback.diagnostics().uploaded_bounds_bytes, 0);
}

#[test]
#[ignore = "真实 GPU：可见性总预算拒绝结构更新时保留上一场景所有 CPU/GPU 资源"]
fn visibility_capacity_failure_is_atomic_before_scene_replacement() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            visibility_budget_bytes: 20_000,
            ..Default::default()
        },
    );
    let mut snapshot = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("old", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    renderer.set_scene(&snapshot);
    let before = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    let mesh = renderer.scene.mesh.instances.clone();
    snapshot.objects = (0..1000)
        .map(|i| CanvasSceneObject::new(format!("new-{i}"), CanvasSceneShape::Cube))
        .collect();
    assert!(matches!(
        renderer.scene.test_update_scene(
            &device,
            &queue,
            &snapshot,
            crate::canvas_scene::CanvasGizmoMode::Hidden
        ),
        Err(
            crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "GPU 可见性容量预算",
                ..
            }
        )
    ));
    assert_eq!(renderer.scene.mesh.instances, mesh);
    assert_eq!(
        super::image::pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue
        ),
        before
    );
}
