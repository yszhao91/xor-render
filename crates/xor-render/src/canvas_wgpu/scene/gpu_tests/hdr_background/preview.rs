//! 生产GPU背景证明：世界方向、平移不变、正交太阳与关闭模式；不以截图代替读回。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};

pub(super) fn verify(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    scene: &mut CanvasSceneSnapshot,
) {
    let mut up = requests.to_vec();
    for view in &mut up[..2] {
        view.view_camera.as_mut().unwrap().camera = fixture::camera([0.0, 1.0, -1.0], true);
    }
    let sky = fixture::draw(renderer, context, &up, "editor-basic-sky-up");
    let sky_pixel = reference::pixel(&sky.hdr, 16, 16);
    assert!(sky_pixel[2] > sky_pixel[0] * 2.0, "仰视应看到蓝色天空");
    let mut down = up.clone();
    for view in &mut down[..2] {
        view.view_camera.as_mut().unwrap().camera = fixture::camera([0.0, -1.0, -1.0], true);
    }
    let ground = fixture::draw(renderer, context, &down, "editor-basic-sky-down");
    let ground_pixel = reference::pixel(&ground.hdr, 16, 16);
    assert!(
        sky_pixel[2] > ground_pixel[2] * 3.0,
        "俯视不能继续显示固定屏幕渐变"
    );
    let mut translated = up.clone();
    for view in &mut translated[..2] {
        let camera = &mut view.view_camera.as_mut().unwrap().camera;
        camera.position = [123.0, 456.0, 789.0];
        camera.target = Some([123.0, 457.0, 788.0]);
    }
    let moved = fixture::draw(
        renderer,
        context,
        &translated,
        "editor-basic-sky-translated",
    );
    assert_eq!(sky.hdr, moved.hdr, "天空不得随相机平移产生视差");
    let mut sun = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    sun.direction = [0.0, -1.0, 1.0];
    scene.lights = vec![sun];
    renderer.set_scene(scene);
    let sunny = fixture::draw(renderer, context, &up, "editor-basic-sky-sun");
    let solar_pixel = reference::pixel(&sunny.hdr, 16, 16);
    assert!(solar_pixel[0] > sky_pixel[0] * 10.0, "太阳盘必须跟随方向光");
    // 正交Game所有像素方向相同，应一致看到太阳；CAD仍只消费自己的clear。
    for y in 0..32 {
        for x in 16..32 {
            assert_eq!(reference::pixel(&sunny.hdr, x, y), solar_pixel);
        }
        for x in 32..48 {
            assert_eq!(
                reference::pixel(&sunny.hdr, x, y),
                reference::pixel(&sky.hdr, x, y)
            );
        }
    }
    scene.lights.clear();
    renderer.set_scene(scene);
}
