//! 逐view作者政策先于渲染事务验证；关闭的旧serde合同仍完整可读。
use super::FrameViewsPlan;
use crate::{
    canvas::{
        CanvasVisibilityDistance, PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest,
        RenderViewCamera,
    },
    canvas_wgpu::camera::OrbitCamera,
};

#[test]
fn explicit_distance_is_per_view_strict_and_old_camera_json_stays_compatible() {
    let orbit = OrbitCamera::default();
    let camera = RenderViewCamera {
        camera: orbit.scene_camera(),
        cut_revision: 0,
        visibility_distance: CanvasVisibilityDistance::Disabled,
    };
    let json = serde_json::to_value(camera).unwrap();
    assert!(json.get("visibility_distance").is_none());
    assert_eq!(
        serde_json::from_value::<RenderViewCamera>(json).unwrap(),
        camera
    );
    let base = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "distance-view".into(),
        rect: PhysicalCanvasRect::new(0, 0, 40, 40),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0; 4],
        view_camera: Some(camera),
    };
    let mut changed = base.clone();
    changed.id = "distance-second".into();
    changed.rect.x = 40;
    changed.view_camera.as_mut().unwrap().visibility_distance =
        CanvasVisibilityDistance::MaxDistance(10.0);
    let plan =
        FrameViewsPlan::plan(&[base.clone(), changed.clone()], [80, 40], &orbit, u32::MAX).unwrap();
    assert_eq!(
        plan.views()[0].visibility_distance,
        CanvasVisibilityDistance::Disabled
    );
    assert_eq!(
        plan.views()[1].visibility_distance,
        CanvasVisibilityDistance::MaxDistance(10.0)
    );
    for value in [0.0, -1.0, f32::INFINITY, f32::NAN] {
        changed.view_camera.as_mut().unwrap().visibility_distance =
            CanvasVisibilityDistance::MaxDistance(value);
        assert!(
            FrameViewsPlan::plan(&[base.clone(), changed.clone()], [80, 40], &orbit, u32::MAX)
                .is_err()
        );
    }
    changed.view_camera.as_mut().unwrap().visibility_distance =
        CanvasVisibilityDistance::MaxDistance(10.0);
    changed.profile = RenderCanvasProfile::Cad;
    assert!(FrameViewsPlan::plan(&[changed], [80, 40], &orbit, u32::MAX).is_err());
}
