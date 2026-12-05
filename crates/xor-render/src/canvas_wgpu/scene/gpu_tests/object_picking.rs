//! 实际应用队列同帧4B查询；Mask覆盖与迟回调身份门不由CPU模拟。
use super::*;
use crate::canvas::{
    CanvasAuxiliaryOutputs, CanvasPointerButton, CanvasPointerInput, CanvasPointerPhase,
    RenderViewCamera,
};
use crate::canvas_scene::CanvasInputOutcome;
use crate::canvas_wgpu::{
    CanvasObjectPickQueue, CanvasObjectPickResult, CanvasObjectPickRoute, WgpuCanvasAttachments,
};
use std::sync::Arc;

mod readonly_surface;

#[test]
#[ignore = "真实GPU：原App队列同帧整数ID、Mask孔洞与旧scene结果拒绝"]
fn production_object_pick_queue_consumes_actual_mask_id_and_rejects_stale_scene() {
    let context = shared_surface::fixture::context(false);
    let (mut scene, assets) = shared_surface::fixture::scene_assets();
    // Blend沿产品显式CPU回退，这个合同专门证明Mask实际覆盖。
    scene.objects.retain(|object| object.id != "blend-excluded");
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Disabled,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        default_directional_light_when_empty: false,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let mut requests = shared_surface::fixture::requests(CanvasAuxiliaryOutputs::NONE);
    requests.truncate(1);
    requests[0].profile = RenderCanvasProfile::Scene3D;
    requests[0].view_camera = Some(RenderViewCamera {
        camera: scene.camera.unwrap(),
        cut_revision: 1,
        visibility_distance: Default::default(),
    });
    let mut queue = CanvasObjectPickQueue::default();
    // 先完成同renderer合法主图，额度预检不借缺失/旧成功诊断冒充已有target。
    assert!(draw(&context, &mut renderer, &mut queue, &mut requests).is_none());
    queue.configure(&context, &renderer, &config, [96, 48]);
    let mut cpu = click(&mut renderer, &mut requests[0], &mut queue, 0.25);
    assert!(!cpu.selection_requested && queue.is_pending());
    let mut hit = draw(&context, &mut renderer, &mut queue, &mut requests);
    for _ in 0..64 {
        if hit.is_some() {
            break;
        }
        hit = draw(&context, &mut renderer, &mut queue, &mut requests);
    }
    let hit = hit.expect("真实4B map必须有界完成");
    let observed = serde_json::json!({"route":format!("{:?}",hit.route),"actual_id":hit.outcome.picked_object_id,"scene_revision":renderer.scene_revision()});
    save("e87-object-pick-actual", &observed);
    assert_eq!(hit.route, CanvasObjectPickRoute::Gpu);
    assert_eq!(
        hit.outcome.picked_object_id.as_deref(),
        Some("back-original"),
        "左半透明孔洞必须拾取真实后表面"
    );
    crate::canvas_wgpu::merge_object_pick_selection(&mut cpu, hit.outcome);
    assert!(cpu.selection_requested && cpu.picked_world_position.is_none());

    click(&mut renderer, &mut requests[0], &mut queue, 0.75);
    queue.request_outputs(&mut requests);
    let frame = encode(&context, &mut renderer, &mut queue, &requests);
    context.submit_frame(frame.finish()).unwrap();
    // 源ID集合相同也不能将旧scene回调写进新作者修订。
    let old_revision = renderer.scene_revision();
    scene.objects[1].position[0] += 0.125;
    renderer.set_scene(&scene);
    assert_ne!(old_revision, renderer.scene_revision());
    assert!(queue
        .finish_frame(true, &renderer, &requests, [96, 48])
        .is_none());
    for _ in 0..64 {
        if !queue.is_pending() {
            break;
        }
        assert!(draw(&context, &mut renderer, &mut queue, &mut requests).is_none());
    }
    save(
        "e87-object-pick-stale-scene",
        &serde_json::json!({"old_scene_revision":old_revision,"current_scene_revision":renderer.scene_revision(),"pending":queue.is_pending()}),
    );
    assert!(
        !queue.is_pending(),
        "被拒绝的旧查询必须退役，不能泄漏在途槽"
    );
}

pub(super) fn click(
    renderer: &mut WgpuCanvasRenderer,
    view: &mut RenderCanvasRequest,
    queue: &mut CanvasObjectPickQueue,
    x: f32,
) -> CanvasInputOutcome {
    let inputs =
        [CanvasPointerPhase::Down, CanvasPointerPhase::Up].map(|phase| CanvasPointerInput {
            phase,
            button: Some(CanvasPointerButton::Left),
            normalized_x: x,
            normalized_y: 0.5,
            delta_x: 0.0,
            delta_y: 0.0,
            modifiers: Default::default(),
        });
    let mut outcome = renderer.handle_view_pointer_inputs(view, &inputs).unwrap();
    queue.defer_selection(renderer, view, &inputs, &mut outcome);
    outcome
}
fn encode(
    context: &Arc<xor_gpu::GpuContext>,
    renderer: &mut WgpuCanvasRenderer,
    queue: &mut CanvasObjectPickQueue,
    requests: &[RenderCanvasRequest],
) -> xor_gpu::GpuFrameEncoder {
    let texture = super::target_budget::support::texture(context.device(), FORMAT, [96, 48]);
    let view = texture.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E87 actual App pick queue"));
    renderer
        .render_frame_with_outputs(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 96,
                height: 48,
                sample_count: 1,
            },
            requests,
            queue,
        )
        .unwrap();
    frame
}
pub(super) fn draw(
    context: &Arc<xor_gpu::GpuContext>,
    renderer: &mut WgpuCanvasRenderer,
    queue: &mut CanvasObjectPickQueue,
    requests: &mut [RenderCanvasRequest],
) -> Option<CanvasObjectPickResult> {
    queue.request_outputs(requests);
    let frame = encode(context, renderer, queue, requests);
    context.submit_frame(frame.finish()).unwrap();
    queue.finish_frame(true, renderer, requests, [96, 48])
}
fn save(label: &str, value: &serde_json::Value) {
    image::save(label, "json", &serde_json::to_vec_pretty(value).unwrap());
}
