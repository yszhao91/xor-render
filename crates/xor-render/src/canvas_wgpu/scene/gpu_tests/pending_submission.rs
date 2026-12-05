//! 后台几何 Pending 必须仍可提交同一宿主 UI 帧，候选就绪后恢复原场景与历史。
use super::*;
use crate::{
    canvas_scene::CanvasGizmoMode,
    canvas_wgpu::{CanvasRenderError, SceneCpuProfile, WgpuCanvasAttachments},
    production::SceneMsaaMode,
};
use std::sync::atomic::AtomicBool;

fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    requests: &[RenderCanvasRequest],
) -> (
    xor_gpu::GpuFrameEncoder,
    wgpu::Texture,
    Result<(), CanvasRenderError>,
) {
    let output = context.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("Pending 后仍可呈现的共同帧附件"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("真实共同宿主帧"));
    let result = renderer.render_frame(
        &mut frame,
        WgpuCanvasAttachments {
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: 64,
            height: 64,
            sample_count: 1,
        },
        requests,
    );
    if matches!(result, Err(CanvasRenderError::ScenePreparationPending)) {
        // 等价于正常 App 吞掉 Pending 后继续绘制工作台；不是裸 Queue 绕过提交。
        let _ui = frame.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("几何准备期间继续显示的 UI"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::GREEN),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }
    (frame, output, result)
}

#[test]
#[ignore = "真实 GPU：真正的场景错误仍取消共同帧，重复 owner 在编码前拒绝"]
fn tracked_preparation_failure_still_cancels_frame_and_duplicate_is_preflighted() {
    let context = super::scene_msaa::fixture::context();
    let config = super::scene_msaa::fixture::config(SceneMsaaMode::Disabled, 256 << 20);
    let (mut scene, assets) = super::scene_msaa::fixture::triangle();
    let mut renderer = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(&assets);
    let requests = [super::scene_msaa::fixture::request(
        "failure",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Scene3D,
    )];
    scene.objects[0].position[0] = f32::NAN;
    renderer.set_scene(&scene);
    let (frame, _output, result) = encode(&mut renderer, &context, &requests);
    assert!(result.is_err() && !matches!(result, Err(CanvasRenderError::ScenePreparationPending)));
    assert!(
        matches!(
            context.submit_frame(frame.finish()),
            Err(xor_gpu::GpuFrameSubmitError::UninstalledParticipant)
        ),
        "不能把真正失败当准备中而放行"
    );
    scene.objects[0].position[0] = 0.0;
    renderer.set_scene(&scene);
    let (mut frame, output, result) = encode(&mut renderer, &context, &requests);
    result.unwrap();
    let before = renderer.resource_diagnostics();
    let view = output.create_view(&Default::default());
    let repeated = renderer.render_frame(
        &mut frame,
        WgpuCanvasAttachments {
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: 64,
            height: 64,
            sample_count: 1,
        },
        &requests,
    );
    assert!(matches!(
        repeated,
        Err(CanvasRenderError::GpuFrameRegistrationFailed { .. })
    ));
    assert_eq!(
        before,
        renderer.resource_diagnostics(),
        "重复参与者必须在资源计划前拒绝"
    );
    context.submit_frame(frame.finish()).unwrap();
}

#[test]
#[ignore = "真实 GPU：编辑触发 CPU 重建后 Pending 不污染 UI 共同帧，候选就绪恢复原图像"]
fn scene_cpu_pending_keeps_shared_ui_submission_and_resumes_after_edit() {
    let context = super::scene_msaa::fixture::context();
    let config = super::scene_msaa::fixture::config(SceneMsaaMode::Disabled, 256 << 20);
    let (mut scene, assets) = super::scene_msaa::fixture::triangle();
    let profile = SceneCpuProfile::from_context(
        &context,
        config,
        CanvasGizmoMode::Hidden,
        Default::default(),
    )
    .unwrap();
    let mut renderer =
        WgpuCanvasRenderer::try_with_context_and_cpu_profile(&context, FORMAT, 1, config, &profile)
            .unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_scene(&scene);
    renderer.set_assets(&assets);
    let requests = [super::scene_msaa::fixture::request(
        "editing",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Scene3D,
    )];
    let mut submissions = 0;
    for edit in 0..3 {
        if edit > 0 {
            let mut object = scene.objects[0].clone();
            object.id = format!("新增对象-{edit}");
            scene.objects.push(object);
            renderer.set_scene(&scene);
        }
        for _ in 0..3 {
            let (frame, output, result) = encode(&mut renderer, &context, &requests);
            assert!(
                matches!(result, Err(CanvasRenderError::ScenePreparationPending)),
                "本轮必须真正进入后台几何等待"
            );
            let receipt = context
                .submit_frame(frame.finish())
                .expect("准备中不能留下未安装槽，宿主 UI 应正常提交");
            submissions += 1;
            assert_eq!(receipt.sequence(), submissions);
            let pixels = super::image::pixels(&output, context.device(), context.queue());
            assert!(pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [0, 255, 0, 255]));
        }
        let (p, s, a) = (profile.clone(), scene.clone(), assets.clone());
        let prepared = std::thread::spawn(move || p.prepare(&s, &a, &AtomicBool::new(false)))
            .join()
            .unwrap()
            .unwrap();
        renderer
            .install_prepared_scene_cpu_with_sources(prepared, &scene, &assets)
            .unwrap();
        let (frame, output, result) = encode(&mut renderer, &context, &requests);
        result.unwrap();
        context.submit_frame(frame.finish()).unwrap();
        submissions += 1;
        let actual = super::image::pixels(&output, context.device(), context.queue());
        let mut reference =
            WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
        reference.set_gizmo_mode(CanvasGizmoMode::Hidden);
        reference.set_scene(&scene);
        reference.set_assets(&assets);
        let (frame, output, result) = encode(&mut reference, &context, &requests);
        result.unwrap();
        context.submit_frame(frame.finish()).unwrap();
        submissions += 1;
        let expected = super::image::pixels(&output, context.device(), context.queue());
        assert_eq!(actual, expected, "准备完成必须回到同一原场景图像");
        assert!(actual
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > 0 && p[1] > 0 && p[2] > 0));
        super::image::save(&format!("pending-resumed-{edit}"), "rgba", &actual);
    }
}
