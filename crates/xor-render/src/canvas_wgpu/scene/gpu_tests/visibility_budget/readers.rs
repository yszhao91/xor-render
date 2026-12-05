//! NoRender只继承Copy依赖；纯Compute/Raster和直接HDR实际读者各自保留。
use super::{support::*, *};
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实GPU：NoRender重放params Copy但不继承旧目录/树纯Compute与Raster owner"]
fn no_render_replay_retains_only_fixed_params_copy_from_stable_visibility_frame() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 65, 1 << 20);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let before = memory(&renderer);
    let budget = budget(&renderer);
    let original = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let empty = encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    let held_empty = empty.encoder.finish();
    drop(original);
    let last = encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    queue.submit([last.encoder.finish()]);
    wait(&device);
    settle(&mut renderer, &device);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        before.params_capacity_bytes,
        "空host只重放固定params Copy，不应持有无消费者的目录/树"
    );
    drop(held_empty);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
#[ignore = "真实GPU：绕过render的直接HDR间接绘制只保留visible/BG bases/args到旧host最后owner"]
fn direct_hdr_indirect_reader_keeps_only_actual_draw_buffers_after_renderer_drop() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 65, 1 << 20);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let before = memory(&renderer);
    let budget = budget(&renderer);
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let mut uploads = pool.begin(&device).unwrap();
    uploads.prepare(&device, 65536).unwrap();
    let mut encoder = device.create_command_encoder(&Default::default());
    let views = super::super::view_plan::resolve(&renderer, &[request([64, 64])], [64, 64]);
    let work = renderer.scene.draw_hdr(
        &mut encoder,
        &mut uploads,
        renderer.scene.targets.as_ref().unwrap(),
        &views,
        CanvasDisplayStyle::Shaded,
        Default::default(),
    );
    assert!(work.indirect_indexed_draw_calls > 0);
    uploads.finish(&mut encoder);
    drop(uploads);
    let held = encoder.finish();
    drop(pool);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        before.visible_capacity_bytes
            + before.bases_capacity_bytes
            + before.indirect_capacity_bytes,
        "直接HDR没有Compute，不得多留params、catalog、scratch、selectors或树"
    );
    drop(held);
    assert_eq!(budget.used_bytes(), 0);
}
