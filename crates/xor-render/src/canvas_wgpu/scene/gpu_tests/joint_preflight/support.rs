//! 独立容量公式、真实Buffer回读和create-new拒绝附件；不替换生产对象。
use super::*;

pub(super) fn config(quota: u64) -> ProductionRendererConfig {
    let mut config = super::super::texture_uploads::config();
    config.gpu_occlusion_producer = true;
    config.occlusion_producer_budget_bytes = quota;
    config
}

pub(super) fn expanded(scene: &CanvasSceneSnapshot, count: usize) -> CanvasSceneSnapshot {
    let mut next = scene.clone();
    for index in 1..count {
        let mut object = scene.objects[0].clone();
        object.id = format!("future-{index}");
        object.position = [0.03 * index as f32, 0.01 * index as f32, 0.0];
        next.objects.push(object);
    }
    next
}

pub(super) fn configured(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    extent: [u32; 2],
) -> frame::Capture {
    frame::encode(
        &mut configured(device, scene, assets, config),
        device,
        queue,
        extent,
    )
    .unwrap()
    .submit(device, queue)
}

pub(super) fn catalog_bytes(objects: u64, limits: &wgpu::Limits) -> u64 {
    // fixture只有一个Opaque三角形bin，每实例一条候选与选中引用。
    8 * objects
        + 32
        + 4 * objects
        + 20
        + u64::from(limits.min_uniform_buffer_offset_alignment).max(16)
        + 16
}

pub(super) fn view_bytes(side: u32, limits: &wgpu::Limits) -> u64 {
    let (mut dimension, mut mip_pixels, mut levels) = (side, 0_u64, 0_u64);
    loop {
        mip_pixels += u64::from(dimension) * u64::from(dimension);
        levels += 1;
        if dimension == 1 {
            break;
        }
        dimension /= 2;
    }
    assert!(limits.max_compute_workgroups_per_dimension * 8 >= side);
    4 * u64::from(side) * u64::from(side)
        + 4 * mip_pixels
        + levels * u64::from(limits.min_uniform_buffer_offset_alignment).max(32)
}

pub(super) fn dirty(
    renderer: &WgpuCanvasRenderer,
) -> (bool, bool, bool, std::collections::HashSet<usize>) {
    (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
        renderer.pending_instances.clone(),
    )
}

pub(super) fn fees(renderer: &WgpuCanvasRenderer) -> [u64; 4] {
    [
        renderer.scene.target_budget.used_bytes(),
        renderer.scene.resident_texture_budget.used_bytes(),
        renderer.scene.local_lighting.budget.used_bytes(),
        renderer.scene.environment.test_budget().used_bytes(),
    ]
}

pub(super) fn read_buffer(
    buffer: &wgpu::Buffer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    assert!(
        buffer.usage().contains(wgpu::BufferUsages::COPY_SRC),
        "回读只能观察真实支持COPY_SRC的Storage表，不能修改生产VB/IB用途"
    );
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("公开整帧准入GPU旧状态回读"),
        size: buffer.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, buffer.size());
    let (sender, receiver) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&staging, wgpu::MapMode::Read, .., move |r| {
        let _ = sender.send(r);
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
    let bytes = staging.slice(..).get_mapped_range().to_vec();
    staging.unmap();
    bytes
}

pub(super) fn save_rejection(
    label: &str,
    error: &CanvasRenderError,
    facts: [u64; 4],
    scope_pending: bool,
    gpu: &[Vec<u8>],
) {
    let json = serde_json::json!({ "error": format!("{error:?}"), "budget_before": facts[0],
        "budget_after": facts[1], "revision_before": facts[2], "revision_after": facts[3],
        "actual_gpu_buffers": gpu, "scope_reset_still_pending": scope_pending });
    super::super::image::save(
        label,
        "json",
        serde_json::to_string_pretty(&json).unwrap().as_bytes(),
    );
}
