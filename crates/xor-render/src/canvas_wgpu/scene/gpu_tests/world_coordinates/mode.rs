//! 零原点仍是严格世界来源；公开模式切换和继承相机经过真实renderer/GPU。
use super::*;

pub(super) fn observe(context: &Arc<xor_gpu::GpuContext>) {
    let (mut local, assets) = surface::fixture::scene_assets();
    let author = local.camera.as_mut().unwrap();
    author.projection = crate::canvas_scene::CanvasProjection::Perspective {
        vertical_fov_degrees: 5.0,
        near: 0.0001,
        far: 10.0,
    };
    // 相机距平面3m，原±1m平面覆盖窄FOV；不能用全背景附件验证继承投影。
    let author_projection = author.projection;
    let frame = CanvasWorldFrame::default();
    let source = support::world(&local, [0.0; 3]);
    let config = support::config(SceneMsaaMode::Disabled, 0);
    let mut actual = support::renderer(context, &assets, config);
    assert!(actual.set_scene(&local));
    assert_eq!(frame.localize(&source).unwrap(), *actual.scene_snapshot());
    let legacy_projection = actual.camera_state().projection;
    assert_ne!(
        legacy_projection, author_projection,
        "旧Orbit相机确有投影钳制"
    );

    // 同snapshot和Default框架仍须首接世界语义；随后同源重复发布才是no-op。
    assert!(actual.set_world_scene(&source, frame).unwrap());
    assert_eq!(actual.camera_state().projection, author_projection);
    assert!(!actual.set_world_scene(&source, frame).unwrap());
    assert!(
        actual.set_scene(&local),
        "零origin不能使退出legacy被错误优化成no-op"
    );
    assert_eq!(actual.camera_state().projection, legacy_projection);
    assert!(actual.set_world_scene(&source, frame).unwrap());
    assert_eq!(actual.camera_state().projection, author_projection);

    let mut changes = crate::canvas_scene::CanvasSceneChangeLog::default();
    changes.record_full();
    assert_eq!(
        actual.sync_scene(&local, &changes).unwrap(),
        crate::canvas_wgpu::CanvasSceneSync::Full
    );
    assert_eq!(
        actual.camera_state().projection,
        legacy_projection,
        "旧sync入口即使同snapshot也须退出零原点world模式"
    );
    assert!(actual.set_world_scene(&source, frame).unwrap());
    assert_eq!(actual.camera_state().projection, author_projection);
    assert!(!actual.set_world_scene(&source, frame).unwrap());

    let mut inherited = surface::fixture::requests(surface::ALL);
    for request in &mut inherited {
        request.view_camera = None;
    }
    let world_views = support::world_requests(&inherited, [0.0; 3]);
    let mut explicit = inherited.clone();
    for request in &mut explicit {
        request.view_camera = Some(RenderViewCamera {
            camera: local.camera.unwrap(),
            cut_revision: 0,
            visibility_distance: CanvasVisibilityDistance::Disabled,
        });
    }
    let mut reference = support::renderer(context, &assets, config);
    reference.set_scene(&local);
    let a = support::submit(
        support::encode_world(&mut actual, context, &world_views, surface::EXTENT).unwrap(),
        context,
        "e66-zero-world-inherited",
    );
    let b = support::submit(
        support::encode_local(&mut reference, context, &explicit),
        context,
        "e66-zero-local-explicit",
    );
    evidence::facts("e66-zero-world-mode-facts", &actual, &a);
    evidence::json(
        "e66-zero-world-mode",
        serde_json::json!({
        "origin":frame.origin(),"author_projection":author_projection,
        "legacy_projection":legacy_projection,"inherited_projection":actual.camera_state().projection,
        "public_transition_sequence":"legacy→world true→world false→legacy true→world true→sync Full→world true→world false",
        "actual_view_cameras":"None继承真实严格相机","reference_view_cameras":"显式作者相机",
        "scope":"真实GpuContext同Device，Direct1×，不重复整套route/MSAA合同"}),
    );
    evidence::equal(&a, &b, "e66-zero-world-inherited-versus-explicit");
    assert!(a.frame.1.iter().all(
        |(metadata, _, _, ids)| metadata.world_frame == frame && ids.iter().any(|id| *id != 0)
    ));
}
