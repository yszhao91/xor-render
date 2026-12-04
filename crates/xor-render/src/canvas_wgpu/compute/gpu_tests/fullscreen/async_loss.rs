//! 原 Graphics Host 的程序、目标池提交与编码边界；不建立裸替代管线。
use super::*;
use crate::canvas_wgpu::{scene::SceneRenderer, CanvasRenderError};

#[test]
#[ignore = "真实GPU/作者Cook：Graphics三处scope后destroy，原目标池不提交且候选退款"]
fn async_graphics_stages_reject_known_device_loss_without_committing_targets() {
    let project = f::Project::new("graphics-async-loss");
    std::fs::write(
        project.root.join("Assets/Compute/reverse.wgsl"),
        include_str!("../../fullscreen/fixtures/two_pass.wgsl"),
    )
    .unwrap();
    let source = project.cook("wgsl");
    let golden: Value = serde_json::from_str(include_str!("../fullscreen_expected.json")).unwrap();
    let case = &golden["numeric_cases"][0];
    for stage in [
        "author graphics program",
        "author Fullscreen resources",
        "author Fullscreen encoding",
    ] {
        let context = f::context();
        let mut renderer = f::renderer(&context, f::config());
        let cold = f::charges(&renderer);
        let target_ledger = renderer.scene.capture_resource_budget();
        let cold_pool = crate::canvas_wgpu::compute::fullscreen::test_access::pool(&renderer);
        let resources = setup::resources(case);
        let reads = setup::reads(case);
        let request = setup::request(&resources, &reads, case);
        let programs = if stage == "author graphics program" {
            vec![]
        } else {
            setup::prepare(&mut renderer, &source, &resources)
        };
        // 编码失效发生在资源已成功提交之后；两张7×5 RGBA16F附件由原池持有，不能当作泄漏。
        // 先走真实成功plan再释放执行Owner，实拍保留资源的基线，不清池、不改预算或丢弃Prepared。
        let target_bytes = if stage == "author Fullscreen encoding" {
            let warm = renderer
                .plan_fullscreen_sequence(&programs, &request)
                .unwrap();
            let expected =
                case["extent"][0].as_u64().unwrap() * case["extent"][1].as_u64().unwrap() * 8 * 2;
            let committed = crate::canvas_wgpu::compute::fullscreen::test_access::pool(&renderer);
            assert_eq!(committed[2] - cold_pool[2], expected);
            drop(warm);
            expected
        } else {
            0
        };
        let baseline = f::charges(&renderer);
        assert_eq!(baseline, [cold[0], cold[1] + target_bytes, cold[2]]);
        let before_pool = crate::canvas_wgpu::compute::fullscreen::test_access::pool(&renderer);
        let hook = SceneRenderer::test_destroy_after_program_scope(stage, context.clone());
        let error = if stage == "author graphics program" {
            pollster::block_on(renderer.prepare_fullscreen_program_async(
                &source,
                &setup::program_request("fs_pattern"),
                &[],
                (&resources).into(),
            ))
            .err()
            .unwrap()
        } else if stage == "author Fullscreen resources" {
            pollster::block_on(renderer.plan_fullscreen_sequence_async(&programs, &request))
                .err()
                .unwrap()
        } else {
            let plan = renderer
                .plan_fullscreen_sequence(&programs, &request)
                .unwrap();
            let mut frame = context.create_frame_encoder(Some("Graphics async失效候选"));
            pollster::block_on(renderer.encode_fullscreen_sequence_async(&mut frame, plan))
                .err()
                .unwrap()
        };
        assert!(hook.fired(), "没有进入实际 {stage} 窗口");
        let ComputeError::Renderer(CanvasRenderError::GpuDeviceLost(actual)) = error else {
            panic!("必须保留原typed loss，实际为 {error:?}");
        };
        assert_eq!(actual, context.device_loss().unwrap());
        if stage != "author Fullscreen encoding" {
            assert_eq!(
                crate::canvas_wgpu::compute::fullscreen::test_access::pool(&renderer),
                before_pool,
                "失败资源候选不能进入已提交目标池"
            );
        } else {
            let after_pool = crate::canvas_wgpu::compute::fullscreen::test_access::pool(&renderer);
            assert_eq!(
                &after_pool[..5],
                &before_pool[..5],
                "原成功附件及idle收费完整保留"
            );
            assert_eq!(after_pool[5], before_pool[5] + 2, "只重用两张原附件");
            assert_eq!(after_pool[6], before_pool[6], "不能靠清池退款冒充无泄漏");
        }
        drop(programs);
        assert_eq!(renderer.scene.compute_test_live_programs(), 0);
        assert_eq!(f::charges(&renderer), baseline);
        eprintln!("Graphics async-loss stage={stage}; cold={cold:?}; retained_targets={target_bytes}; baseline={baseline:?}; after={:?}; pool={:?}",
            f::charges(&renderer), crate::canvas_wgpu::compute::fullscreen::test_access::pool(&renderer));
        drop(renderer);
        assert_eq!(target_ledger.used_bytes(), 0, "原池Owner释放后全部退款");
    }
}
