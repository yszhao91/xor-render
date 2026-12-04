//! 真实编码阶段按成功帧归属，稳定帧不能继承上帧Delta成本，失败不能发布成功诊断。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "真实 GPU：CPU准备分项按成功帧关联、稳定清零及预算失败不覆盖"]
fn cpu_preparation_phases_reset_per_successful_frame_and_preserve_rejected_truth() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            upload_staging_budget_bytes: 65536,
            ..Default::default()
        },
    );
    let scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    assert!(renderer.diagnostics().preparation.recorded);
    assert!(renderer.diagnostics().preparation.scene_resources_cpu_ns > 0);
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                position: Some([0.3, 0.0, 0.0]),
                ..Default::default()
            }],
        })
        .unwrap();
    render_frame(&mut renderer, &device, &queue);
    let phases = renderer.diagnostics().preparation;
    assert!(phases.recorded);
    assert!(phases.delta_instance_plan_cpu_ns > 0);
    assert!(phases.delta_bounds_plan_cpu_ns > 0);
    assert!(phases.instance_cache_commit_cpu_ns > 0);
    assert!(phases.delta_bounds_commit_cpu_ns > 0);
    assert!(
        phases.scene_resources_cpu_ns
            >= phases.delta_instance_plan_cpu_ns
                + phases.delta_bounds_plan_cpu_ns
                + phases.delta_material_plan_cpu_ns
                + phases.delta_capacity_prepare_cpu_ns
                + phases.instance_cache_commit_cpu_ns
                + phases.delta_bounds_commit_cpu_ns
    );
    render_frame(&mut renderer, &device, &queue);
    let stable = renderer.diagnostics().preparation;
    assert!(stable.recorded && stable.upload_pool_begin_cpu_ns > 0);
    assert_eq!(
        stable.scene_resources_cpu_ns
            + stable.delta_instance_plan_cpu_ns
            + stable.delta_bounds_plan_cpu_ns
            + stable.instance_cache_commit_cpu_ns
            + stable.delta_bounds_commit_cpu_ns,
        0
    );
    let (texture, pending) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    let before = renderer.diagnostics().clone();
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                position: Some([0.6, 0.0, 0.0]),
                ..Default::default()
            }],
        })
        .unwrap();
    let view = texture.create_view(&Default::default());
    let mut rejected = device.create_command_encoder(&Default::default());
    assert!(matches!(
        renderer.render(
            WgpuCanvasTarget {
                device: &device,
                queue: &queue,
                encoder: &mut rejected,
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[]
        ),
        Err(CanvasRenderError::UploadBudgetExceeded { .. })
    ));
    assert_eq!(
        renderer.diagnostics(),
        &before,
        "拒绝编码不能伪发布新帧或覆盖上次CPU阶段"
    );
    queue.submit([pending.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().frame_index, before.frame_index + 1);
    assert!(
        renderer
            .diagnostics()
            .preparation
            .delta_instance_plan_cpu_ns
            > 0
    );
}
