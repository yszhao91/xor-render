//! 较早帧完成时，后续尚未提交的编码读者仍须保护暂存资源。

use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

fn move_part(renderer: &mut WgpuCanvasRenderer, x: f32) {
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                position: Some([x, 0.0, 0.0]),
                ..Default::default()
            }],
        })
        .unwrap();
}

#[test]
#[ignore = "真实 GPU：前帧完成不能映射后续未提交帧还要读取的暂存块"]
fn completed_prefix_keeps_unsubmitted_copy_readers_alive() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    renderer.set_scene(&scene);
    let (_, first) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    move_part(&mut renderer, -0.5);
    let (middle_texture, middle) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    assert!(renderer.diagnostics().replayed_upload_bytes > 0);
    queue.submit([first.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    move_part(&mut renderer, 0.5);
    // begin 退役首帧，但 middle 的完成 guard 仍持有其暂存来源。
    let (last_texture, last) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    queue.submit([middle.finish(), last.finish()]);
    let mut reference = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    for (x, texture) in [(-0.5, middle_texture), (0.5, last_texture)] {
        scene.objects[0].position[0] = x;
        reference.set_scene(&scene);
        let expected = super::image::pixels(
            &render_frame(&mut reference, &device, &queue),
            &device,
            &queue,
        );
        assert!(super::image::pixels(&texture, &device, &queue) == expected);
    }
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().replayed_upload_bytes, 0);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
}
