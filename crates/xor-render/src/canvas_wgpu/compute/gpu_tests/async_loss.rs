//! 原公共 Compute 的程序、资源和编码三处 await 发布边界，使用实际 Device.destroy。
use super::super::*;
use super::{fixture as f, requests};
use crate::canvas_wgpu::{scene::SceneRenderer, CanvasRenderError};

#[test]
#[ignore = "真实GPU/作者Cook：Compute三处scope完成后destroy，不交付候选且退款"]
fn async_compute_stages_reject_known_device_loss_without_leaking_candidates() {
    let project = f::Project::new("async-loss");
    let source = project.cook("wgsl");
    for stage in [
        "author Compute program",
        "author Compute resources",
        "author Compute encoding",
    ] {
        let context = f::context();
        let mut renderer = f::renderer(&context, f::config());
        let baseline = f::charges(&renderer);
        let request = requests::request(19, 17);
        let program =
            (stage != "author Compute program").then(|| f::prepared(&mut renderer, &source, 3));
        let hook = SceneRenderer::test_destroy_after_program_scope(stage, context.clone());
        let error = if let Some(program) = &program {
            if stage == "author Compute resources" {
                pollster::block_on(renderer.plan_compute_async(program, &request))
                    .err()
                    .unwrap()
            } else {
                let plan = renderer.plan_compute(program, &request).unwrap();
                let mut frame = context.create_frame_encoder(Some("Compute async失效候选"));
                pollster::block_on(renderer.encode_compute_async(&mut frame, plan))
                    .err()
                    .unwrap()
            }
        } else {
            pollster::block_on(renderer.prepare_compute_program_async(
                &source,
                &ComputeProgramRequest {
                    entry: "main".into(),
                    overrides: vec![],
                },
                &request,
            ))
            .err()
            .unwrap()
        };
        assert!(hook.fired(), "没有进入实际 {stage} 窗口");
        let ComputeError::Renderer(CanvasRenderError::GpuDeviceLost(actual)) = error else {
            panic!("必须保留原typed loss，实际为 {error:?}");
        };
        assert_eq!(actual, context.device_loss().unwrap());
        assert_eq!(actual.reason(), wgpu::DeviceLostReason::Destroyed);
        drop(program);
        assert_eq!(
            renderer.scene.compute_test_live_programs(),
            0,
            "拒绝后不保留程序候选"
        );
        assert_eq!(f::charges(&renderer), baseline, "{stage} 候选票据退款");
    }
}
