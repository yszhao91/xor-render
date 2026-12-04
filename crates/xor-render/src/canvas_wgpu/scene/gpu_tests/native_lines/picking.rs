//! 原App异步整数ID拾取队列确实选择2V1E0F，CPU不得退回立方体。
use super::*;
use crate::canvas_wgpu::{CanvasObjectPickQueue, CanvasObjectPickRoute};
#[test]
#[ignore = "真实GPU：默认CAD原生线通过原App对象拾取队列"]
fn authored_line_native_actual_object_pick_queue_uses_gpu_without_cube_proxy() {
    let context = shared_surface::fixture::context(false);
    let (scene, assets) = fixture::scene();
    let mut renderer = fixture::renderer(&context, SceneMsaaMode::Msaa4x, &scene, &assets);
    let mut requests = fixture::requests(&scene);
    for request in &mut requests {
        request.auxiliary_outputs = CanvasAuxiliaryOutputs::NONE;
    }
    let mut queue = CanvasObjectPickQueue::default();
    assert!(
        super::super::object_picking::draw(&context, &mut renderer, &mut queue, &mut requests)
            .is_none()
    );
    let config = ProductionRendererConfig {
        scene_msaa: SceneMsaaMode::Msaa4x,
        ..Default::default()
    };
    queue.configure(&context, &renderer, &config, shared_surface::EXTENT);
    let cpu =
        super::super::object_picking::click(&mut renderer, &mut requests[1], &mut queue, 0.25);
    assert!(!cpu.selection_requested && queue.is_pending());
    assert!(
        cpu.picked_object_id.is_none(),
        "原生无面线不得用Cube CPU proxy命中"
    );
    let mut hit = None;
    for _ in 0..64 {
        hit =
            super::super::object_picking::draw(&context, &mut renderer, &mut queue, &mut requests);
        if hit.is_some() {
            break;
        }
    }
    let hit = hit.expect("实际原队列有界返回，不伪造CPU命中");
    assert_eq!(hit.route, CanvasObjectPickRoute::Gpu);
    assert_eq!(hit.outcome.picked_object_id.as_deref(), Some("near-source"));
}
