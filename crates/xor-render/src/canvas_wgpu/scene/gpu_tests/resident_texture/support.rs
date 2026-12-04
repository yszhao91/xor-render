//! 复用E33真实生产HDR输出；只改变常驻额度，始终保持同一Shaded质量配置。
use super::*;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn config(limit: u64) -> ProductionRendererConfig {
    let mut config = frame::config(1024 * 1024 * 1024);
    config.resident_texture_budget_bytes = limit;
    config
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn configured(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_scene(scene);
    renderer.set_assets(assets);
    renderer
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn make(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    limit: u64,
) -> WgpuCanvasRenderer {
    configured(device, scene, assets, config(limit))
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<frame::Pending, CanvasRenderError> {
    frame::encode(renderer, device, queue, EXTENT)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> frame::Capture {
    encode(renderer, device, queue)
        .unwrap()
        .submit(device, queue)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn compare(
    label: &str,
    actual: &frame::Capture,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) {
    frame::compare(
        label,
        actual,
        &frame::fresh(device, queue, scene, assets, EXTENT),
    );
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn settle(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
) {
    drop(renderer.upload_pool.begin(device).unwrap());
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn owner(
    renderer: &WgpuCanvasRenderer,
    key: &str,
) -> TextureOwner {
    renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource(key)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn bank(
    renderer: &WgpuCanvasRenderer,
) -> [TextureOwner; 4] {
    renderer.scene.materials.as_ref().unwrap().test_fallbacks()
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn assert_current(
    renderer: &WgpuCanvasRenderer,
    asset_bytes: u64,
    resources: u32,
    mips: u32,
) {
    let stats = renderer.scene.materials.as_ref().unwrap().resident_stats();
    assert_eq!(stats.current_capacity_bytes, BASELINE + asset_bytes);
    assert_eq!(stats.current_asset_capacity_bytes, asset_bytes);
    assert_eq!(stats.fallback_capacity_bytes, BASELINE);
    assert_eq!((stats.resource_count, stats.mip_levels), (resources, mips));
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn texture_upload_bytes(
    renderer: &WgpuCanvasRenderer,
) -> u64 {
    let stats = renderer.diagnostics();
    let mapped = if renderer.scene.pipelines.storage_instances {
        0
    } else {
        stats.uploaded_material_parameter_bytes
    };
    stats.frame_upload_bytes + mapped
        - stats.scene_upload_bytes()
        - (super::super::super::parameters::SCENE_PARAMS_SIZE + 48)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn assert_budget_error(
    error: CanvasRenderError,
    requested: u64,
    live: u64,
    quota: u64,
) {
    assert!(
        matches!(error, CanvasRenderError::GpuResourceBudgetExceeded {
        resource: "常驻材质纹理", requested_bytes, reserved_bytes, max_bytes
    } if (requested_bytes,reserved_bytes,max_bytes)==(requested,live,quota)),
        "错误必须明确本次新增/已有活版本/额度: {error:?}"
    );
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn rejection(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> CanvasRenderError {
    match encode(renderer, device, queue) {
        Err(error) => error,
        Ok(_) => panic!("预算不足必须拒绝"),
    }
}
