//! 空三角资源不能因shape占位变成Cube；普通内置几何合同不变。
use super::*;
#[test]
fn imported_zero_triangle_asset_does_not_fallback_to_cube_cpu_pick() {
    let camera = OrbitCamera::default();
    let ray = camera.ray([0.5, 0.5], 16.0 / 9.0);
    let mut object = CanvasSceneObject::new("wire", CanvasSceneShape::Cube);
    object.mesh_asset = Some("native".into());
    object.position = [0.0, 0.9, 0.0];
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    assert!(pick_object(camera, &scene, &ray, [0.5, 0.5], 16.0 / 9.0).is_none());
    scene.objects[0].mesh_asset = None;
    assert_eq!(
        pick_object(camera, &scene, &ray, [0.5, 0.5], 16.0 / 9.0).map(|o| o.id.as_str()),
        Some("wire")
    );
}
