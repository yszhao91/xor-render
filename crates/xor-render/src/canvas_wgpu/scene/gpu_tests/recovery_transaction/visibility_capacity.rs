//! 可见性目录超限发生在整个恢复提交前，随后重试真正Compute/indirect并读回输出。
use super::super::resident_texture::fixtures;
use super::*;

fn versions(
    renderer: &WgpuCanvasRenderer,
) -> (
    crate::canvas_wgpu::scene::visibility::VisibilityTestBuffers,
    u64,
) {
    let scene = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap();
    (scene.test_admission_buffers(), scene.capacity_bytes)
}

fn writable_rows(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<Vec<u32>> {
    // catalog只mapped初始化不含COPY_SRC；其身份由versions覆盖，回读实际Compute输出与空间排列。
    versions(renderer)
        .0
        .iter()
        .skip(1)
        .map(|buffer| {
            super::super::visibility::read_buffer(device, queue, buffer, 0, buffer.size())
        })
        .collect()
}

#[test]
#[ignore = "真实GPU：权威恢复可见性容量拒绝保留CPU/实际GPU目录，修正后Compute/indirect和HDR与fresh一致"]
fn recovery_visibility_capacity_refusal_preserves_old_catalog_and_retries() {
    let (device, queue) = support::gpu_device(true);
    let mut config = support::config(524288);
    config.gpu_visibility = true;
    config.gpu_spatial_visibility = true;
    config.visibility_budget_bytes = 32768;
    let base = fixtures::scene();
    let red = fixtures::assets([180, 30, 20, 255], 1, [37, 19], false);
    let blue = fixtures::assets([30, 20, 180, 255], 2, [37, 19], false);
    let mut renderer = support::configured(&device, &base, &red, config);
    assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
    support::draw(&mut renderer, &device, &queue, [64, 64]);
    support::settle(&mut renderer, &device);
    drop(frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap());
    support::assert_rebuild(&mut renderer, &device);
    renderer.set_assets(&blue);
    renderer.set_scene(&support::expanded(&base, 1024));
    let frozen = state::FrozenState::capture(&renderer, &base);
    let old_versions = versions(&renderer);
    let old_rows = writable_rows(&renderer, &device, &queue);
    let old_tables = raw::tables(&renderer, &device, &queue);
    for _ in 0..2 {
        assert!(
            matches!(support::rejection(&mut renderer,&device,&queue,[80,80]),CanvasRenderError::SceneBufferCapacityExceeded {resource:"GPU 可见性容量预算",required_bytes,max_bytes:32768} if required_bytes>32768)
        );
        frozen.assert_unchanged(&renderer);
        assert_eq!(versions(&renderer), old_versions);
        assert_eq!(writable_rows(&renderer, &device, &queue), old_rows);
        assert_eq!(raw::tables(&renderer, &device, &queue), old_tables);
        support::assert_rebuild(&mut renderer, &device);
    }
    let mut corrected = base.clone();
    corrected.objects[0].position[0] = 0.12;
    renderer.set_scene(&corrected);
    drop(frozen);
    let actual = support::draw(&mut renderer, &device, &queue, [80, 80]);
    let after = versions(&renderer);
    for (old, new) in old_versions.0.iter().zip(&after.0) {
        assert_ne!(old, new);
    }
    assert!(after.1 <= 32768);
    let mut fresh = support::configured(&device, &corrected, &blue, config);
    let expected = support::draw(&mut fresh, &device, &queue, [80, 80]);
    support::compare("recovery-visibility-retry", &actual, &expected);
    assert_eq!(
        writable_rows(&renderer, &device, &queue),
        writable_rows(&fresh, &device, &queue),
        "实际Compute可见索引/indirect与空间树输出一致"
    );
    assert!(
        writable_rows(&renderer, &device, &queue)[1][1] > 0,
        "indirect.instance_count必须由GPU生成"
    );
    raw::asset(
        &renderer,
        &device,
        &queue,
        &blue,
        "recovery-visibility-blue",
    );
    support::assert_settled(&mut renderer, &device);
}
