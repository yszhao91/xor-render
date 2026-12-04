//! Held A/B必须读真正submitted A；取消/NoRender/预算拒绝不能晋升，last reader退款。
use super::*;
pub(super) fn run(context: &Arc<xor_gpu::GpuContext>, samples: SceneMsaaMode) {
    let mut renderer = fixture::renderer(context, samples);
    let budget = renderer.scene.instance_buffers.resource_budget().clone();
    assert_eq!(
        renderer
            .scene
            .particles
            .diagnostics()
            .last_submitted_sequence,
        None
    );
    let a = fixture::encode(&mut renderer, context, 0.0);
    let b = fixture::encode(&mut renderer, context, 1.0 / 60.0);
    assert_eq!(
        renderer
            .scene
            .particles
            .diagnostics()
            .last_submitted_sequence,
        None,
        "编码尚未提交不能成为previous"
    );
    let seq_a = io::verify(a, context, 2, &format!("e98-{samples:?}-held-a"));
    let seq_b = io::verify(b, context, 4, &format!("e98-{samples:?}-held-b"));
    assert!(seq_b > seq_a);
    let cancelled = fixture::encode(&mut renderer, context, 2.0 / 60.0);
    drop(cancelled);
    assert_eq!(
        renderer
            .scene
            .particles
            .diagnostics()
            .last_submitted_sequence,
        Some(seq_b)
    );
    let d = fixture::encode(&mut renderer, context, 2.0 / 60.0);
    let held = d.particles.clone();
    let seq_d = io::verify(d, context, 6, &format!("e98-{samples:?}-after-cancel"));
    // NoRender即使Host时间变化也不占state/advance；已有提交资源仍计费。
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    renderer.set_simulation_time_seconds(4.0 / 60.0).unwrap();
    let mut empty = context.create_frame_encoder(Some("E98 NoRender"));
    renderer
        .render_frame(
            &mut empty,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[],
        )
        .unwrap();
    context.submit_frame(empty.finish()).unwrap();
    assert_eq!(
        renderer
            .scene
            .particles
            .diagnostics()
            .last_submitted_sequence,
        Some(seq_d)
    );
    let failed = fixture::encode(&mut renderer, context, 3.0 / 60.0);
    renderer.scene.fail_next_temporal_prepare();
    io::reject(failed, context);
    assert_eq!(
        renderer
            .scene
            .particles
            .diagnostics()
            .last_submitted_sequence,
        Some(seq_d)
    );
    let old = renderer.scene_snapshot().clone();
    let mut huge = old.clone();
    huge.particle_emitters[0].parameters.capacity = 4096;
    renderer.set_scene(&huge);
    let mut rejected = context.create_frame_encoder(Some("E98 original quota rejection"));
    let before = budget.used_bytes();
    assert!(matches!(
        renderer.render_frame(
            &mut rejected,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1
            },
            &[fixture::request()]
        ),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(budget.used_bytes(), before);
    assert_eq!(
        renderer
            .scene
            .particles
            .diagnostics()
            .last_submitted_sequence,
        Some(seq_d)
    );
    drop(rejected);
    renderer.set_scene(&old);
    // 同原Graph有exact三Storage压紧目录和真实depth输入，四PSO不按emitter叠加。
    let graph = renderer.scene.graph.passes();
    assert!(
        graph.contains(&ProductionPass::ParticleSimulation)
            && graph.contains(&ProductionPass::ParticleCompact)
            && graph.contains(&ProductionPass::ParticleDraw)
            && graph.contains(&ProductionPass::ParticleReactive)
    );
    // 此目录属于最后编码候选；不是回滚后伪称同submitted D身份。
    // 每次编码的真实Graph/owner身份在fixture::encode当次严格核对。
    assert_eq!(
        renderer.scene.graph.particle_layout().emitters[0].buffers[1].logical_bytes,
        8192
    );
    assert_eq!(renderer.scene.particles.prepared_pipeline_count(), 4);
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(
        budget.used_bytes(),
        held.1.bytes(),
        "只剩同真正Buffer配对的old owner，不得提前退款"
    );
    drop(held);
    assert_eq!(budget.used_bytes(), 0);
}
