use super::super::*;
use super::{fixture as f, requests};
use crate::canvas_wgpu::CanvasRenderError;
use serde_json::json;
use std::{sync::Arc, time::Duration};
pub(super) fn run() {
    let context = f::context();
    let project = f::Project::new("lifecycle");
    let source = project.cook("wgsl");
    let config = crate::production::ProductionRendererConfig {
        scene_optional_pipeline_limit: 1,
        ..f::config()
    };
    let mut renderer = f::renderer(&context, config);
    let baseline = f::charges(&renderer);
    let mut prepare_boundary_cases = Vec::new();
    // 同一真实生命周期门验证两事务：坏dispatch/Copy配方不能阻断合法BGL程序。
    for invalid_kind in ["dispatch", "readback"] {
        let valid = requests::request(19, 71);
        let mut invalid = valid.clone();
        if invalid_kind == "dispatch" {
            invalid.workgroups[0] = u32::MAX;
        } else {
            invalid.readback[0].offset = u64::MAX;
        }
        let prepared = renderer
            .prepare_compute_program(
                &source,
                &ComputeProgramRequest {
                    entry: "main".into(),
                    overrides: vec![],
                },
                &invalid,
            )
            .unwrap();
        assert_eq!(
            f::charges(&renderer),
            baseline,
            "prepare不得执行资源预付/创建"
        );
        assert_eq!(f::attempts(&prepared), 0);
        let error = renderer.plan_compute(&prepared, &invalid).unwrap_err();
        assert!(matches!(error, ComputeError::Invalid(_)));
        assert_eq!(f::charges(&renderer), baseline);
        assert_eq!(f::attempts(&prepared), 0);
        let plan = renderer.plan_compute(&prepared, &valid).unwrap();
        let mut frame = context.create_frame_encoder(Some("prepare versus execution boundary"));
        let ticket = renderer.encode_compute(&mut frame, plan).unwrap();
        let sequence = context.submit_frame(frame.finish()).unwrap().sequence();
        let result = f::read(&context, ticket).unwrap();
        let actual = requests::decode(result.buffers()[0].bytes());
        let expected = requests::expected(19, 3, 71);
        assert_eq!(actual, expected);
        prepare_boundary_cases.push(json!({"invalid_kind":invalid_kind,"plan_refusal":error.to_string(),"count":19,"seed":71,"gain":3,"actual":actual,"expected":expected,"sequence":sequence}));
        drop((result, prepared));
        assert_eq!(f::charges(&renderer), baseline);
        assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    }
    let program = f::prepared(&mut renderer, &source, 3);
    let weak = Arc::downgrade(&program.owner);
    let clone = program.clone();
    drop(clone);
    assert_eq!(renderer.scene.compute_test_live_programs(), 1);
    let request = requests::request(19, u32::MAX);
    let plan = renderer.plan_compute(&program, &request).unwrap();
    let execution = Arc::downgrade(plan.owner.as_ref().unwrap());
    let mut cancelled = context.create_frame_encoder(Some("Compute Host cancel"));
    let ticket = renderer.encode_compute(&mut cancelled, plan).unwrap();
    drop(program);
    assert_eq!(renderer.scene.compute_test_live_programs(), 1);
    assert!(matches!(
        renderer.prepare_compute_program(
            &source,
            &ComputeProgramRequest {
                entry: "main".into(),
                overrides: vec![]
            },
            &request
        ),
        Err(ComputeError::Renderer(
            CanvasRenderError::SceneProgramBudgetExceeded {
                prepared_pipelines: 1,
                requested_pipelines: 1,
                max_pipelines: 1
            }
        ))
    ));
    drop(cancelled);
    assert!(weak.strong_count() > 0, "未消费Ticket仍保GPU读者");
    assert!(matches!(
        f::read(&context, ticket),
        Err(ComputeError::NotSubmitted)
    ));
    assert_eq!(weak.strong_count(), 0);
    assert_eq!(execution.strong_count(), 0);
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    assert_eq!(f::charges(&renderer), baseline);
    assert!(
        !renderer.upload_pool.scene_recovery_pending(),
        "Compute取消不能制造Scene作者重放义务"
    );
    let program = f::prepared(&mut renderer, &source, 3);
    let foreign_renderer = f::renderer(&context, f::config());
    let foreign_before = f::charges(&foreign_renderer);
    assert!(matches!(
        foreign_renderer.plan_compute(&program, &request),
        Err(ComputeError::Invalid(_))
    ));
    assert_eq!(f::charges(&foreign_renderer), foreign_before);
    // 真正跨Context错误必须在claim之前，故该空帧仍可提交而没有遗留未安装槽。
    let other = f::context();
    let mut foreign_frame = other.create_frame_encoder(Some("expected foreign Compute refusal"));
    let plan = renderer.plan_compute(&program, &request).unwrap();
    assert!(matches!(
        renderer.encode_compute(&mut foreign_frame, plan),
        Err(ComputeError::ContextMismatch)
    ));
    other.submit_frame(foreign_frame.finish()).unwrap();
    other
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    assert_eq!(f::charges(&renderer), baseline);
    let mut old_frame = context.create_frame_encoder(Some("Compute Host old encoded"));
    let old_plan = renderer
        .plan_compute(&program, &requests::request(8, 101))
        .unwrap();
    let old_weak = Arc::downgrade(old_plan.owner.as_ref().unwrap());
    let old_ticket = renderer.encode_compute(&mut old_frame, old_plan).unwrap();
    let mut new_frame = context.create_frame_encoder(Some("Compute Host new encoded"));
    let new_plan = renderer
        .plan_compute(&program, &requests::request(8, 509))
        .unwrap();
    let new_weak = Arc::downgrade(new_plan.owner.as_ref().unwrap());
    let new_ticket = renderer.encode_compute(&mut new_frame, new_plan).unwrap();
    let new_sequence = context.submit_frame(new_frame.finish()).unwrap().sequence();
    let old_sequence = context.submit_frame(old_frame.finish()).unwrap().sequence();
    assert!(old_sequence > new_sequence);
    let new_result = f::read(&context, new_ticket).unwrap();
    let old_result = f::read(&context, old_ticket).unwrap();
    assert_eq!(new_result.submission_sequence(), Some(new_sequence));
    assert_eq!(old_result.submission_sequence(), Some(old_sequence));
    assert_eq!(
        requests::decode(new_result.buffers()[0].bytes()),
        requests::expected(8, 3, 509)
    );
    assert_eq!(
        requests::decode(old_result.buffers()[0].bytes()),
        requests::expected(8, 3, 101)
    );
    assert_eq!(old_weak.strong_count(), 0);
    assert_eq!(new_weak.strong_count(), 0, "CPU结果不牵留GPU Owner");
    let held = f::charges(&renderer);
    assert_eq!(held[0], baseline[0]);
    assert_eq!(held[2], baseline[2]);
    assert!(held[1] > baseline[1], "CPU结果仍真实收费");
    drop((old_result, new_result));
    assert_eq!(f::charges(&renderer), baseline);
    drop(program);
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    project.record("lifecycle",&json!({"prepare_boundary_cases":prepare_boundary_cases,"old_sequence":old_sequence,"new_sequence":new_sequence,"cpu_results_only_charges":held,"final_charges":f::charges(&renderer)}));
}
pub(super) fn device_loss() {
    let context = f::context();
    let project = f::Project::new("loss");
    let source = project.cook("xsl");
    let mut renderer = f::renderer(&context, f::config());
    let before = f::charges(&renderer);
    let program = f::prepared(&mut renderer, &source, 3);
    let request = requests::request(19, 51);
    let mut frame = context.create_frame_encoder(Some("Compute Host actual loss"));
    let plan = renderer.plan_compute(&program, &request).unwrap();
    let ticket = renderer.encode_compute(&mut frame, plan).unwrap();
    let receipt = context.submit_frame(frame.finish()).unwrap();
    context.device().destroy();
    let loss_deadline = web_time::Instant::now() + Duration::from_secs(2);
    while web_time::Instant::now() < loss_deadline {
        let _ = context.device().poll(wgpu::PollType::Poll);
        if context.ensure_available().is_err() {
            break;
        }
        std::thread::yield_now();
    }
    assert!(
        context.ensure_available().is_err(),
        "真实destroy必须收到同设备loss而非假标记"
    );
    let charges = f::charges(&renderer);
    let attempts = f::attempts(&program);
    assert!(matches!(
        renderer.compute_target(),
        Err(ComputeError::DeviceLost(_))
    ));
    assert!(matches!(
        renderer.plan_compute(&program, &request),
        Err(ComputeError::DeviceLost(_))
    ));
    assert_eq!(attempts, f::attempts(&program));
    assert_eq!(charges, f::charges(&renderer));
    let (send, recv) = std::sync::mpsc::sync_channel(1);
    ticket.read_async(move |r| send.send(r).unwrap());
    let result = recv.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(result, Err(ComputeError::DeviceLost(_))),
        "丢失不能发布有效零数组：{result:?}"
    );
    drop(program);
    let retire_deadline = web_time::Instant::now() + Duration::from_secs(2);
    while renderer.scene.compute_test_live_programs() != 0
        && web_time::Instant::now() < retire_deadline
    {
        let _ = context.device().poll(wgpu::PollType::Poll);
        std::thread::yield_now();
    }
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    assert_eq!(f::charges(&renderer), before);
    project.record("device-loss",&json!({"actual_submitted_sequence":receipt.sequence(),"device_loss":context.device_loss().map(|e|e.to_string()),"final_charges":f::charges(&renderer)}));
}
