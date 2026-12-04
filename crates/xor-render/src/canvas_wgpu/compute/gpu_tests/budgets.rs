//! 额度来自同一实际计划的账本差值；少1B必须在任何新Buffer创建前拒绝。
use super::super::*;
use super::{fixture as f, requests};
use crate::{canvas_wgpu::CanvasRenderError, production::ProductionRendererConfig};
use serde_json::json;
pub(super) fn run() {
    let context = f::context();
    let project = f::Project::new("budgets");
    let source = project.cook("wgsl");
    let mut probe = f::renderer(&context, f::config());
    let program = f::prepared(&mut probe, &source, 3);
    let before = f::charges(&probe);
    let request = requests::request(19, 91);
    let plan = probe.plan_compute(&program, &request).unwrap();
    let during = f::charges(&probe);
    let delta = std::array::from_fn::<_, 3, _>(|i| during[i] - before[i]);
    assert_eq!(delta[0], 168);
    assert_eq!(delta[2], 168);
    assert!(delta[1] > 152, "读回GPU+CPU+目录/Arc真实收费");
    drop(plan);
    assert_eq!(f::charges(&probe), before);
    drop((program, probe));
    let mut cases = vec![];
    for domain in 0..3 {
        for short in [true, false] {
            let mut config = f::config();
            let filler_upload = 65_536;
            let limit = if domain == 2 {
                filler_upload + delta[domain] - u64::from(short)
            } else {
                before[domain] + delta[domain] - u64::from(short)
            };
            match domain {
                0 => config.scene_table_budget_bytes = limit,
                1 => config.target_budget_bytes = limit,
                2 => config.upload_staging_budget_bytes = limit,
                _ => unreachable!(),
            }
            let mut renderer = f::renderer(&context, config);
            let program = f::prepared(&mut renderer, &source, 3);
            let filler = if domain == 2 {
                Some(
                    renderer
                        .plan_compute(&program, &requests::request(8190, 19))
                        .unwrap(),
                )
            } else {
                None
            };
            let base = f::charges(&renderer);
            if domain == 2 {
                assert_eq!(base[2], filler_upload);
            }
            let attempts = f::attempts(&program);
            let plan = renderer.plan_compute(&program, &request);
            if short {
                match (domain, plan) {
                    (
                        0 | 1,
                        Err(ComputeError::Capacity {
                            required_bytes,
                            limit_bytes,
                        }),
                    ) => {
                        assert_eq!(required_bytes, limit + 1);
                        assert_eq!(limit_bytes, limit);
                    }
                    (
                        2,
                        Err(ComputeError::Renderer(CanvasRenderError::UploadBudgetExceeded {
                            max_bytes,
                            ..
                        })),
                    ) => assert_eq!(max_bytes, limit),
                    (_, other) => panic!("错误域或非精确拒绝 domain={domain} {other:?}"),
                }
                assert_eq!(
                    f::attempts(&program),
                    attempts,
                    "费用失败不准先创建任一Buffer"
                );
                assert_eq!(f::charges(&renderer), base, "部分票据完整回滚");
            } else {
                let plan = plan.unwrap();
                assert!(plan.will_execute());
                assert_eq!(f::charges(&renderer)[domain], limit, "精确额度必须完整占满");
                let mut frame = context.create_frame_encoder(Some("Compute Host exact budget"));
                let ticket = renderer.encode_compute(&mut frame, plan).unwrap();
                context.submit_frame(frame.finish()).unwrap();
                let result = f::read(&context, ticket).unwrap();
                assert_eq!(
                    requests::decode(result.buffers()[0].bytes()),
                    requests::expected(19, 3, 91)
                );
                drop(result);
                assert_eq!(f::charges(&renderer), base);
            }
            cases.push(json!({"domain":domain,"short_by_one":short,"limit":limit,"before":base,"after":f::charges(&renderer),"buffer_creation_attempts":f::attempts(&program)-attempts}));
            drop(filler);
            drop(program);
            assert_eq!(renderer.scene.compute_test_live_programs(), 0);
            assert_eq!(f::charges(&renderer)[0], before[0]);
            assert_eq!(f::charges(&renderer)[1], before[1]);
            assert_eq!(f::charges(&renderer)[2], before[2]);
        }
    }
    // 0额度仍为0；不会为首程序抬高原ProgramBudget。
    let mut zero = f::renderer(
        &context,
        ProductionRendererConfig {
            scene_optional_pipeline_limit: 0,
            ..f::config()
        },
    );
    assert!(matches!(
        zero.prepare_compute_program(
            &source,
            &ComputeProgramRequest {
                entry: "main".into(),
                overrides: vec![]
            },
            &request
        ),
        Err(ComputeError::Renderer(
            CanvasRenderError::SceneProgramBudgetExceeded {
                requested_pipelines: 1,
                max_pipelines: 0,
                ..
            }
        ))
    ));
    assert_eq!(zero.scene.compute_test_live_programs(), 0);
    project.record("budgets",&json!({"observed_plan_delta":delta,"cases":cases,"raw_policy":"program prepare and plan are separate transactions"}));
}
