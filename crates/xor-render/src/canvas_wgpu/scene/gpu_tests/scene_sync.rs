//! 验证来源日志经两个真实 GPU 场景独立消费，失败不推进游标。
use super::*;
use crate::canvas_scene::{CanvasInstanceUpdate, CanvasSceneChangeLog};
use crate::canvas_wgpu::CanvasSceneSync;

#[test]
#[ignore = "真实 GPU：独立视口消费、稳定上传与原子失败重试"]
fn source_log_keeps_independent_renderers_and_retries_failed_updates() {
    let (device, queue) = device(false);
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    scene.objects[0].cast_shadows = false;
    let mut log = CanvasSceneChangeLog::default();
    log.record_full();
    let mut first = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut second = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    for renderer in [&mut first, &mut second] {
        assert_eq!(
            renderer.sync_scene(&scene, &log).unwrap(),
            CanvasSceneSync::Full
        );
        render_frame(renderer, &device, &queue);
    }
    let snapshot_pointer = first.scene_snapshot.objects.as_ptr();
    assert_eq!(
        first.sync_scene(&scene, &log).unwrap(),
        CanvasSceneSync::Unchanged
    );
    render_frame(&mut first, &device, &queue);
    assert_eq!(first.diagnostics().scene_upload_bytes(), 0);
    scene.objects[0].position[1] = 2.0;
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        position: Some(scene.objects[0].position),
        ..Default::default()
    }]);
    assert_eq!(
        first.sync_scene(&scene, &log).unwrap(),
        CanvasSceneSync::Instances { objects: 1 }
    );
    render_frame(&mut first, &device, &queue);
    assert_eq!(first.diagnostics().uploaded_instance_bytes, 112);
    assert_eq!(first.scene_snapshot.objects.as_ptr(), snapshot_pointer);
    scene.objects[0].selected = true;
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        selected: Some(true),
        ..Default::default()
    }]);
    assert_eq!(
        second.sync_scene(&scene, &log).unwrap(),
        CanvasSceneSync::Instances { objects: 1 }
    );
    assert_eq!(second.scene_snapshot, scene);
    let before = first.scene_revision();
    let original = first.scene_snapshot.clone();
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        scale: Some([0.0; 3]),
        ..Default::default()
    }]);
    assert!(first.sync_scene(&scene, &log).is_err());
    assert_eq!(first.scene_revision(), before);
    assert_eq!(first.scene_snapshot, original);
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        scale: Some([1.0; 3]),
        ..Default::default()
    }]);
    first.sync_scene(&scene, &log).unwrap();
    assert_eq!(first.scene_snapshot, scene);
    scene
        .objects
        .push(CanvasSceneObject::new("extra", CanvasSceneShape::Cube));
    log.record_full();
    for renderer in [&mut first, &mut second] {
        assert_eq!(
            renderer.sync_scene(&scene, &log).unwrap(),
            CanvasSceneSync::Full
        );
        assert_eq!(renderer.scene_snapshot, scene);
        render_frame(renderer, &device, &queue);
    }
}
