//! 局部灯全帧取消与跨视图最坏工作量的生产准入合同。
use super::local_lighting_lifecycle::pixels;
use super::local_lighting_support::{config, encode, fixture};
use super::*;
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "真实GPU：所有未提交多灯帧丢弃后重新初始化灯表，稳定帧仍零行上传"]
fn all_cancelled_local_light_frames_reinitialize_the_authoritative_table() {
    let (device, queue) = device(false);
    let (scene, assets) = fixture(6);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config());
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let (_, abandoned) = encode(&mut renderer, &device, &queue).unwrap();
    drop(abandoned);
    let actual = pixels(&mut renderer, &device, &queue);
    assert_eq!(
        renderer.diagnostics().local_lighting.uploaded_light_bytes,
        6 * 64
    );
    let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config());
    reference.set_assets(&assets);
    reference.set_scene(&scene);
    assert_eq!(actual, pixels(&mut reference, &device, &queue));
    super::image::save("local-all-cancelled-recovered", "rgba", &actual);
    pixels(&mut renderer, &device, &queue);
    assert_eq!(
        renderer.diagnostics().local_lighting.uploaded_light_bytes,
        0
    );
}

#[test]
#[ignore = "真实设备限制：多视图合计64M最坏候选写入在任何对象/灯表提交前拒绝"]
fn many_views_share_one_frame_tile_work_budget() {
    let (device, _) = device(false);
    let (mut scene, _) = fixture(1024);
    // 六灯颜色渐变fixture在千灯时会产生负值；工作预算输入须先符合灯表数值域。
    for light in &mut scene.lights {
        light.color = [0.2, 0.3, 0.4];
    }
    let renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config());
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "work-limit".into(),
        rect: PhysicalCanvasRect::new(0, 0, 4096, 4096),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
    };
    let requests = vec![request; 5];
    let error = renderer.scene.plan_light_frame(
        &device,
        &scene,
        &crate::canvas_wgpu::scene::gpu_tests::view_plan::resolve(
            &renderer,
            &requests,
            [4096, 4096],
        ),
        true,
    );
    assert!(matches!(
        error,
        Err(CanvasRenderError::InvalidSceneLight {
            reason: "整帧局部灯最坏覆盖写入超过64M工作预算"
        })
    ));
    assert!(renderer.scene.local_lighting.table.rows.is_empty());
    assert!(renderer.scene.local_lighting.views.is_empty());
    assert!(renderer
        .scene
        .plan_light_frame(
            &device,
            &scene,
            &crate::canvas_wgpu::scene::gpu_tests::view_plan::resolve(
                &renderer,
                &requests[..4],
                [4096, 4096]
            ),
            true
        )
        .is_ok());
}
