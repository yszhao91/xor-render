//! 在真实异步 scope 完成与候选发布之间销毁设备；不使用假 loss 或另一套 GPU 创建。
use super::super::{asset_admission, scene_msaa::fixture as f};
use super::*;
use crate::canvas_wgpu::scene::SceneRenderer;

fn assert_loss(error: CanvasRenderError, context: &Arc<GpuContext>) {
    let CanvasRenderError::GpuDeviceLost(actual) = error else {
        panic!("需要原 typed device loss，实际为 {error:?}");
    };
    assert_eq!(actual, context.device_loss().expect("实际 destroy 的回调"));
    assert_eq!(actual.reason(), wgpu::DeviceLostReason::Destroyed);
}

#[test]
#[ignore = "真实GPU：factory scope后实际销毁，拒绝交付已失效Renderer"]
fn async_initialization_rechecks_loss_before_publishing_renderer() {
    let context = f::context();
    let hook = SceneRenderer::test_destroy_after_program_scope(
        "renderer initial resources and programs",
        context.clone(),
    );
    let error = pollster::block_on(WgpuCanvasRenderer::try_with_context_async(
        &context,
        FORMAT,
        1,
        config(),
    ))
    .err()
    .expect("校验等待后设备已失效，不能交付Renderer");
    assert!(hook.fired(), "必须经过原scope完成窗口");
    assert_loss(error, &context);
}

fn scene_loss(recovery: bool, shader_fault: bool) {
    let context = f::context();
    let (mut scene, assets) = f::triangle();
    let mut renderer = renderer(&context, &scene, &assets);
    let requests = [f::request(
        "async-loss",
        PhysicalCanvasRect::new(0, 0, 32, 32),
        RenderCanvasProfile::Game,
    )];
    if recovery {
        // 真实编码后丢弃完整命令，由原上传池判定全取消，不能手改重建标记。
        drop(f::encode(&mut renderer, &context, [32, 32], &requests, 1, true, false).unwrap());
        {
            let pending = renderer.upload_pool.begin(context.device()).unwrap();
            assert!(pending.scene_rebuild_required);
        }
        scene.objects[0].material.inline_surface.alpha_mode =
            crate::production::RenderAlphaMode::Blend;
        scene.objects[0].material.inline_surface.base_color[3] = 0.5;
        renderer.set_scene(&scene);
    }
    let before = asset_admission::snapshot(&renderer);
    let accounts = ledgers(&renderer);
    let charged: Vec<_> = accounts.iter().map(ResourceBudget::used_bytes).collect();
    renderer.scene.test_fail_program_preparation = shader_fault;
    let hook = SceneRenderer::test_destroy_after_program_scope(
        "scene future fixed programs",
        context.clone(),
    );
    let error = f::encode(&mut renderer, &context, [32, 32], &requests, 1, true, false)
        .err()
        .expect("已失效候选不可发布或成功编码");
    assert!(
        hook.fired(),
        "必须触发实际late程序scope，不能以更早拒绝冒充回归"
    );
    if shader_fault {
        assert!(
            matches!(error, CanvasRenderError::ProgramPreparationFailed { .. }),
            "原shader fault不能被晚到loss覆盖"
        );
    } else {
        assert_loss(error, &context);
    }
    assert_eq!(
        asset_admission::snapshot(&renderer),
        before,
        "不得晋升几何/身份"
    );
    assert_eq!(
        accounts
            .iter()
            .map(ResourceBudget::used_bytes)
            .collect::<Vec<_>>(),
        charged,
        "候选全部退款"
    );
}

#[test]
#[ignore = "真实GPU：常规程序scope后destroy，旧几何/身份/预算保持"]
fn async_normal_frame_does_not_publish_after_device_loss() {
    scene_loss(false, false);
}

#[test]
#[ignore = "真实GPU：实际全取消恢复scope后destroy，恢复候选不发布"]
fn async_recovery_frame_does_not_publish_after_device_loss() {
    scene_loss(true, false);
}

#[test]
#[ignore = "真实GPU：实际无效WGSL与destroy同时出现，保留原先shader错误"]
fn async_shader_failure_keeps_priority_over_later_device_loss() {
    scene_loss(false, true);
}
