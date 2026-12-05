//! 真实生产入口、同配置独立fresh及持久恢复标记；不替换生产GPU附件。
use super::*;

pub(super) fn config(staging_bytes: u64) -> ProductionRendererConfig {
    let mut config = frame::config(1024 * 1024 * 1024);
    config.upload_staging_budget_bytes = staging_bytes;
    config.max_pending_upload_frames = 8;
    config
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

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    extent: [u32; 2],
) -> frame::Capture {
    frame::encode(renderer, device, queue, extent)
        .unwrap()
        .submit(device, queue)
}

pub(super) fn fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    extent: [u32; 2],
) -> frame::Capture {
    draw(
        &mut configured(device, scene, assets, config),
        device,
        queue,
        extent,
    )
}

pub(super) fn compare(label: &str, actual: &frame::Capture, expected: &frame::Capture) {
    frame::compare(label, actual, expected);
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    drop(renderer.upload_pool.begin(device).unwrap());
}

pub(super) fn assert_rebuild(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    let frame = renderer.upload_pool.begin(device).unwrap();
    assert!(
        frame.scene_rebuild_required,
        "取消/拒绝后必须仍请求权威恢复"
    );
    drop(frame);
    assert_eq!(
        renderer.upload_pool.test_pending_transfer_count(),
        0,
        "纯拒绝不得制造假pending日志"
    );
}

pub(super) fn assert_settled(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    let frame = renderer.upload_pool.begin(device).unwrap();
    assert!(!frame.scene_rebuild_required);
    drop(frame);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    assert!(!renderer.assets_dirty && !renderer.scene_dirty && !renderer.lighting_dirty);
    assert!(renderer.pending_instances.is_empty());
}

pub(super) fn rejection(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    extent: [u32; 2],
) -> CanvasRenderError {
    match frame::encode(renderer, device, queue, extent) {
        Err(error) => error,
        Ok(_) => panic!("恢复合同应拒绝此输入"),
    }
}

pub(super) fn gpu_device(storage: bool) -> (wgpu::Device, wgpu::Queue) {
    device_with_limits(
        false,
        (!storage).then_some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    )
}

pub(super) fn assert_layout(renderer: &WgpuCanvasRenderer, storage: bool) {
    assert_eq!(
        renderer.scene.instance_buffers.storage_buffers().is_some(),
        storage,
        "必须实际执行指定实例ABI路径"
    );
    assert_eq!(
        renderer.diagnostics().capabilities.instance_abi_version,
        if storage { 8 } else { 6 }
    );
}

pub(super) fn expanded(base: &CanvasSceneSnapshot, count: usize) -> CanvasSceneSnapshot {
    let mut next = base.clone();
    next.objects = (0..count)
        .map(|index| {
            let mut object = base.objects[0].clone();
            object.id = format!("recovery-part-{index}");
            object.position[0] += ((index % 16) as f32 - 7.5) * 0.005;
            object.position[1] += (index / 16) as f32 * 0.003;
            object
        })
        .collect();
    next
}

pub(super) fn planned_bytes(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    extent: [u32; 2],
) -> u64 {
    let requests = [frame::request(extent)];
    let target = renderer
        .scene
        .plan_frame_targets(device, &requests, extent)
        .unwrap();
    let views = crate::canvas_wgpu::views::FrameViewsPlan::plan(
        &requests,
        extent,
        &renderer.camera,
        renderer
            .scene_snapshot
            .camera
            .map_or(u32::MAX, |camera| camera.cull_mask.bits()),
    )
    .unwrap();
    let inputs = crate::canvas_wgpu::scene::RecoveryInputs {
        named_parameter_replay: &[],
        lightmap_source: None,
        environment_replay: Default::default(),
        assets: &renderer.asset_snapshot,
        scene: &renderer.scene_snapshot,
        views: &views,
        extent,
        gizmo_mode: renderer.gizmo_mode,
        display_style: renderer.display_style,
        max_chunk_bytes: device.limits().max_buffer_size.min(16 * 1024 * 1024)
            / wgpu::COPY_BUFFER_ALIGNMENT
            * wgpu::COPY_BUFFER_ALIGNMENT,
    };
    let plan = renderer
        .scene
        .plan_scene_recovery(device, inputs, target)
        .unwrap();
    plan.staging_bytes_total
}
